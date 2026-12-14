//! Z-ROX: links the trainer into the running game (from outside, or from inside as a mod).

#[cfg(windows)]
pub mod win {
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    use zrox_layout::game::SUPPORTED;
    use zrox_patch::pe::Pe;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        CONTEXT, CONTEXT_CONTROL_AMD64, FlushInstructionCache, GetThreadContext, ReadProcessMemory, WriteProcessMemory,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD,
        THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS,
        VirtualAllocEx, VirtualProtectEx, VirtualQueryEx,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThreadId, GetProcessId, OpenProcess, OpenThread, PROCESS_ALL_ACCESS, ResumeThread, SuspendThread, THREAD_GET_CONTEXT,
        THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
    };

    const SECTION: &str = ".zrox";

    /// What to write: the linked section (for the game's preferred base) and the hook.
    struct Link {
        image_base: u64,
        size_of_image: u32,
        section_rva: u32,
        section: Vec<u8>,
        relocs: Vec<u32>,
        hook_site: u32,
        hook_old: Vec<u8>,
        hook_new: Vec<u8>,
        /// The prologue hook's trampoline in the section: its offset and how many bytes it relocates.
        trampoline: Option<(usize, usize)>,
    }

    /// Runs inside the process that holds the game (a build that loads this as a mod): waits for
    /// the game image to be in memory, then links the trainer in, as `run` does from outside.
    pub fn run_in_process(log: &dyn Fn(&str)) -> Result<String, String> {
        // SAFETY: the pseudo handle of this process.
        let process = unsafe { GetCurrentProcess() };
        let base = loop {
            if let Some(b) = find_image(process, SUPPORTED.timestamp, SUPPORTED.size_of_image) {
                break b;
            }
            std::thread::sleep(Duration::from_secs(1));
        };
        log(&format!("game image found at {base:#x}"));
        // The host is still setting the game up: give it time, and try again while it is the
        // memory around the image that is not free yet.
        std::thread::sleep(Duration::from_secs(20));
        let mut last = String::new();
        for attempt in 1..=40 {
            match link_into(process, base, false) {
                Ok(m) => return Ok(m),
                Err(e) if e.starts_with("no free memory") => {
                    log(&format!("attempt {attempt}: {e}"));
                    if attempt == 1 {
                        log(&memory_map(process, base));
                    }
                    last = e;
                    std::thread::sleep(Duration::from_secs(5));
                }
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    /// The regions after the game image, for the log: what keeps the memory from being free.
    fn memory_map(process: HANDLE, base: usize) -> String {
        let mut out = String::from("memory after the game image (address size state):");
        let mut at = base;
        let mut shown = 0;
        while shown < 40 {
            let Some(m) = query(process, at) else { break };
            let start = m.BaseAddress as usize;
            if start + m.RegionSize > base {
                let state = match m.State {
                    MEM_FREE => "free",
                    MEM_COMMIT => "commit",
                    _ => "reserve",
                };
                out.push_str(&format!("\n  {start:#x} {:#x} {state}", m.RegionSize));
                shown += 1;
            }
            let next = start.wrapping_add(m.RegionSize);
            if next <= at {
                break;
            }
            at = next;
        }
        out
    }

    pub fn run() -> Result<String, String> {
        println!("Z-ROX trainer injector");
        println!("waiting for the game to run (start it with any build)...");
        let (pid, process, base) = wait_for_game(SUPPORTED.timestamp, SUPPORTED.size_of_image);
        println!("found the game in process {pid} at {base:#x}");
        link_into(process, base, true)
    }

    fn link_into(process: HANDLE, base: usize, close: bool) -> Result<String, String> {
        // The game file the build started (its command line names it), else one found or picked.
        let game = match game_from_command_line(process) {
            Some(p) => p,
            None => zrox_patch::find::game()?,
        };
        println!("game file: {}", game.display());
        let first = link(&game, None)?;
        let result = match place(process, base, &first) {
            Some(Place::Above(at)) => {
                let rva = (at - base) as u32;
                let link = if rva == first.section_rva { first } else { link(&game, Some(rva))? };
                inject(process, base, &link, at)
            }
            // No room after the image (the host puts its own libraries there): the section goes
            // below it, linked as if it were after it, then adjusted for where it really is.
            Some(Place::Below(at)) => inject(process, base, &first, at),
            None => Err("no free memory near the game for the trainer; nothing was changed".to_string()),
        };
        if close {
            // SAFETY: our handle.
            unsafe { CloseHandle(process) };
        }
        result
    }

    /// Links the built-in trainer alone (nothing from or into the game folder) as the patcher
    /// would, and takes out what goes into memory.
    fn link(game: &std::path::Path, section_rva: Option<u32>) -> Result<Link, String> {
        let dll = zrox_patch::easy::default_mod().ok_or("this Z-ROX.exe carries no trainer")?;
        let config = zrox_patch::config_text(&zrox_patch::easy::default_config()?).map_err(|e| e.0)?;
        let inputs = [zrox_patch::ModInput { name: "zrox-trainer".into(), dll, config }];
        let exe = std::fs::read(game).map_err(|e| format!("cannot read {}: {e}", game.display()))?;
        let (out, report) = zrox_patch::patch_mods_at(&exe, &inputs, &SUPPORTED, section_rva).map_err(|e| e.0)?;
        let pe = Pe::parse(&exe).map_err(|e| e.0)?;
        let out_pe = Pe::parse(&out).map_err(|e| e.0)?;
        let sec = out_pe
            .sections
            .iter()
            .find(|s| s.name() == SECTION)
            .ok_or("the linked file has no .zrox section")?;
        let raw = out
            .get(sec.raw_offset as usize..(sec.raw_offset + sec.raw_size) as usize)
            .ok_or("the .zrox section runs past the file")?;
        let mut section = raw.to_vec();
        section.resize(sec.virtual_size.max(sec.raw_size) as usize, 0);
        let hook_len = report.trampoline.map_or(5, |t| (t.relocated as usize).max(5));
        let hook_old = pe.bytes(&exe, report.hook_site, hook_len).map_err(|e| e.0)?.to_vec();
        let hook_new = out_pe.bytes(&out, report.hook_site, hook_len).map_err(|e| e.0)?.to_vec();
        println!("linked {} mod(s): {} bytes, hook at {:#x}", report.mods.len(), section.len(), report.hook_site);
        Ok(Link {
            image_base: pe.image_base,
            size_of_image: pe.size_of_image,
            section_rva: sec.virtual_address,
            section,
            relocs: report.new_relocs,
            hook_site: report.hook_site,
            hook_old,
            hook_new,
            trampoline: report.trampoline.map(|t| ((t.rva - sec.virtual_address) as usize, t.relocated as usize)),
        })
    }

    fn read(process: HANDLE, at: usize, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        let mut got = 0usize;
        // SAFETY: `buf` holds `len` bytes.
        let ok = unsafe { ReadProcessMemory(process, at as *const c_void, buf.as_mut_ptr().cast(), len, &mut got) };
        (ok != 0 && got == len).then_some(buf)
    }

    fn write(process: HANDLE, at: usize, data: &[u8]) -> bool {
        let mut put = 0usize;
        // SAFETY: `data` holds `data.len()` bytes.
        let ok = unsafe { WriteProcessMemory(process, at as *const c_void, data.as_ptr().cast(), data.len(), &mut put) };
        ok != 0 && put == data.len()
    }

    fn query(process: HANDLE, at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
        // SAFETY: a plain out struct.
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let n = unsafe { VirtualQueryEx(process, at as *const c_void, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
        (n != 0).then_some(m)
    }

    fn u32_at(b: &[u8], o: usize) -> u32 {
        b.get(o..o + 4).map_or(0, |s| u32::from_le_bytes(s.try_into().unwrap()))
    }

    /// The game image in `process`: a region starting with this build's PE headers.
    fn find_image(process: HANDLE, timestamp: u32, size_of_image: u32) -> Option<usize> {
        let mut at = 0usize;
        while let Some(m) = query(process, at) {
            let base = m.BaseAddress as usize;
            let readable = m.State == MEM_COMMIT && m.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0 && m.Protect != 0;
            if readable && m.AllocationBase as usize == base && m.RegionSize >= 0x1000 {
                if let Some(h) = read(process, base, 0x400) {
                    let nt = u32_at(&h, 0x3C) as usize;
                    if h.starts_with(b"MZ")
                        && h.get(nt..nt + 4) == Some(b"PE\0\0".as_slice())
                        && u32_at(&h, nt + 8) == timestamp
                        && u32_at(&h, nt + 24 + 56) == size_of_image
                    {
                        return Some(base);
                    }
                }
            }
            let next = base.wrapping_add(m.RegionSize);
            if next <= at {
                break;
            }
            at = next;
        }
        None
    }

    /// The process' command line (`NtQueryInformationProcess`, ProcessCommandLineInformation).
    fn command_line(process: HANDLE) -> Option<String> {
        type Query = unsafe extern "system" fn(HANDLE, u32, *mut c_void, u32, *mut u32) -> i32;
        // SAFETY: ntdll is always loaded; the export has this signature.
        let query: Query = unsafe {
            let ntdll = GetModuleHandleW(windows_sys::core::w!("ntdll.dll"));
            core::mem::transmute(GetProcAddress(ntdll, c"NtQueryInformationProcess".as_ptr().cast())?)
        };
        let mut buf = vec![0u64; 8192];
        let mut got = 0u32;
        // SAFETY: `buf` holds 64 KiB; class 60 writes a UNICODE_STRING pointing into it.
        let status = unsafe { query(process, 60, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut got) };
        if status < 0 {
            return None;
        }
        let bytes: &[u8] = unsafe { core::slice::from_raw_parts(buf.as_ptr().cast(), buf.len() * 8) };
        let len = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
        let ptr = u64::from_le_bytes(bytes[8..16].try_into().ok()?) as usize;
        let start = ptr.checked_sub(buf.as_ptr() as usize)?;
        let text = bytes.get(start..start + len)?;
        let wide: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&wide))
    }

    /// The supported game file named on the build's command line (`victory.exe run <game.exe> ...`).
    fn game_from_command_line(process: HANDLE) -> Option<std::path::PathBuf> {
        let line = command_line(process)?;
        let mut args = Vec::new();
        let (mut cur, mut quoted) = (String::new(), false);
        for c in line.chars() {
            match c {
                '"' => quoted = !quoted,
                ' ' | '\t' if !quoted => {
                    if !cur.is_empty() {
                        args.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(c),
            }
        }
        if !cur.is_empty() {
            args.push(cur);
        }
        args.into_iter()
            .skip(1)
            .map(std::path::PathBuf::from)
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_absolute())
            .find(|p| zrox_patch::find::validate_game(p).is_ok())
    }

    fn processes() -> Vec<(u32, String)> {
        let mut all = Vec::new();
        // SAFETY: snapshot walk with a sized entry.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return all;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                all.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len])));
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        all
    }

    /// Looks through the running programs (VIctory builds first) until one holds the game image.
    fn wait_for_game(timestamp: u32, size_of_image: u32) -> (u32, HANDLE, usize) {
        let me = std::process::id();
        loop {
            let mut list = processes();
            list.retain(|(pid, _)| *pid != me && *pid > 4);
            list.sort_by_key(|(_, name)| !name.to_ascii_lowercase().contains("victory"));
            for (pid, _) in list {
                // SAFETY: plain handle open; closed below unless returned.
                let p = unsafe { OpenProcess(PROCESS_ALL_ACCESS, 0, pid) };
                if p.is_null() {
                    continue;
                }
                if let Some(base) = find_image(p, timestamp, size_of_image) {
                    return (pid, p, base);
                }
                unsafe { CloseHandle(p) };
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }

    enum Place {
        Above(usize),
        Below(usize),
    }

    /// Windows hands out new memory at 64 KiB boundaries: the first free stretch at one past the
    /// game image that holds the section, close enough for the game's 32-bit jumps to reach; failing
    /// that, the last one below the image.
    fn place(process: HANDLE, base: usize, link: &Link) -> Option<Place> {
        const GRAIN: usize = 0x1_0000;
        const REACH: usize = 0x6000_0000;
        let size = link.section.len();
        let mut at = (base + link.section_rva as usize).next_multiple_of(GRAIN);
        let limit = base + REACH;
        while at + size < limit {
            let Some(m) = query(process, at) else { break };
            let end = m.BaseAddress as usize + m.RegionSize;
            if m.State == MEM_FREE && end >= at + size {
                return Some(Place::Above(at));
            }
            at = end.next_multiple_of(GRAIN);
        }
        // Below: walk up to the image, keeping the last free stretch that fits (the nearest to it).
        // (A query answers from the page asked about, so the walk goes forward.)
        let mut found = None;
        let mut at = base.saturating_sub(REACH).next_multiple_of(GRAIN);
        while at < base {
            let Some(m) = query(process, at) else { break };
            let start = m.BaseAddress as usize;
            let end = (start + m.RegionSize).min(base);
            if m.State == MEM_FREE && end >= start + size {
                let cand = (end - size) / GRAIN * GRAIN;
                if cand >= start {
                    found = Some(cand);
                }
            }
            if end <= at {
                break;
            }
            at = end.next_multiple_of(GRAIN).max(end);
        }
        if let Some(at) = found {
            return Some(Place::Below(at));
        }
        None
    }

    fn inject(process: HANDLE, base: usize, link: &Link, at: usize) -> Result<String, String> {
        let site = base + link.hook_site as usize;
        let now = read(process, site, link.hook_new.len()).ok_or("cannot read the game's code")?;
        if now != link.hook_old {
            // An older copy hooked here: a jump out of the game image into its section. The new
            // copy takes the hook over; the old one stays in memory, no longer called.
            let older = now.first() == Some(&0xE9) && {
                let rel = i32::from_le_bytes(now[1..5].try_into().unwrap()) as i64;
                let to = (site as i64 + 5 + rel) as usize;
                to < base || to >= base + link.size_of_image as usize
            };
            if !older {
                return Err("the game's code at the hook is not what this game version should have; nothing was changed".into());
            }
            println!("an older Z-ROX is in this game: replacing it (unload it from its menu first for a clean switch)");
        }
        // The section was linked to sit at `linked`; `shift` is how far from there it really goes.
        let linked = base + link.section_rva as usize;
        let shift = at as i64 - linked as i64;
        // Rebase the section's pointers from the preferred base to where the game is, and those
        // that point into the section itself to where it really is.
        let mut section = link.section.clone();
        let delta = (base as u64).wrapping_sub(link.image_base);
        for &r in &link.relocs {
            let o = (r - link.section_rva) as usize;
            let mut v = u64::from_le_bytes(section[o..o + 8].try_into().unwrap()).wrapping_add(delta);
            if shift != 0 && (linked as u64..(linked + section.len()) as u64).contains(&v) {
                v = v.wrapping_add(shift as u64);
            }
            section[o..o + 8].copy_from_slice(&v.to_le_bytes());
        }
        let mut link_hook_new = link.hook_new.clone();
        if shift != 0 {
            let fits = |v: i64| i32::try_from(v).map_err(|_| "the trainer would be too far from the game's code".to_string());
            // The trampoline's jump back into the game, and the hook's jump into the section.
            if let Some((off, len)) = link.trampoline {
                let at = off + len + 1;
                let rel = i32::from_le_bytes(section[at..at + 4].try_into().unwrap()) as i64;
                section[at..at + 4].copy_from_slice(&fits(rel - shift)?.to_le_bytes());
            }
            let rel = i32::from_le_bytes(link_hook_new[1..5].try_into().unwrap()) as i64;
            link_hook_new[1..5].copy_from_slice(&fits(rel + shift)?.to_le_bytes());
        }
        // SAFETY: a fresh region in the game process at exactly `at`.
        let got = unsafe {
            VirtualAllocEx(process, at as *const c_void, section.len(), MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE)
        };
        if got as usize != at {
            return Err(format!("could not get memory at {at:#x} in the game; nothing was changed"));
        }
        if !write(process, at, &section) {
            return Err("could not write the trainer into the game's memory".into());
        }
        println!("trainer written at {at:#x} ({} bytes, {} pointers rebased)", section.len(), link.relocs.len());
        hook(process, site, &link.hook_old, &link_hook_new)?;
        Ok("Z-ROX is in the game. Open the menu with F4 or RB + D-pad left.".into())
    }

    /// Writes the hook with every game thread paused, none of them inside the bytes it changes.
    fn hook(process: HANDLE, site: usize, _old: &[u8], new: &[u8]) -> Result<(), String> {
        // SAFETY: our process handle.
        let pid = unsafe { GetProcessId(process) };
        let len = new.len();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let threads = suspend_all(pid);
            let inside = threads.iter().any(|&t| rip(t).is_some_and(|r| r > site && r < site + len));
            if !inside {
                let mut old = 0u32;
                // SAFETY: the game's own code page; protection restored after.
                let ok = unsafe { VirtualProtectEx(process, site as *const c_void, len, PAGE_EXECUTE_READWRITE, &mut old) != 0 }
                    && write(process, site, new);
                unsafe {
                    let mut tmp = 0u32;
                    if old != 0 {
                        VirtualProtectEx(process, site as *const c_void, len, old, &mut tmp);
                    }
                    FlushInstructionCache(process, site as *const c_void, len);
                }
                resume_all(threads);
                return if ok { Ok(()) } else { Err("could not write the hook into the game's code".into()) };
            }
            resume_all(threads);
            if Instant::now() > until {
                return Err("a game thread stayed inside the hooked code; try again".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn suspend_all(pid: u32) -> Vec<HANDLE> {
        let mut out = Vec::new();
        // SAFETY: plain query; this thread must never suspend itself.
        let me = unsafe { GetCurrentThreadId() };
        // SAFETY: snapshot walk; each opened thread is suspended and kept for `resume_all`.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snap == INVALID_HANDLE_VALUE {
                return out;
            }
            let mut e: THREADENTRY32 = std::mem::zeroed();
            e.dwSize = size_of::<THREADENTRY32>() as u32;
            let mut ok = Thread32First(snap, &mut e);
            while ok != 0 {
                if e.th32OwnerProcessID == pid && e.th32ThreadID != me {
                    let t = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, e.th32ThreadID);
                    if !t.is_null() {
                        if SuspendThread(t) != u32::MAX {
                            out.push(t);
                        } else {
                            CloseHandle(t);
                        }
                    }
                }
                ok = Thread32Next(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }

    fn resume_all(threads: Vec<HANDLE>) {
        for t in threads {
            // SAFETY: threads we suspended.
            unsafe {
                ResumeThread(t);
                CloseHandle(t);
            }
        }
    }

    fn rip(thread: HANDLE) -> Option<usize> {
        // SAFETY: an aligned CONTEXT asking for the control registers only.
        let mut c: CONTEXT = unsafe { std::mem::zeroed() };
        c.ContextFlags = CONTEXT_CONTROL_AMD64;
        (unsafe { GetThreadContext(thread, &mut c) } != 0).then_some(c.Rip as usize)
    }
}
