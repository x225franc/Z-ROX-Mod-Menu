//! The cheats of the Cheat Engine table a `.CT` file, as menu pages.
//!
//! The table drives the game through its script commands (called by hash); so does this module
//! (`Game::call_by_hash`), with the same arguments the table uses. Toggles that the game forgets
//! (a new ped, a new vehicle, a mission reload) are re-applied by one periodic pulse while any of
//! them is on.

use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use zrox::commands::{self, Args};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Flow, Game, Result, ScriptHandle, TaskId, Vec3};

// ---- Script commands (hash -> signature, as the table calls them) ----
mod n {
    pub const IGNORE_ALL: u64 = 0x76DA47ADCB9CF589; // (ped, bool)
    pub const SET_VISIBLE: u64 = 0x37B27ED0E86B4B03; // (entity, bool)
    pub const POLICE_OFF: u64 = 0xBD98CF676638B3A1; // (bool)
    pub const NO_REPORTS: u64 = 0xD41C3E867A5D4652; // (bool)
    pub const LAW_INCIDENT_ID: u64 = 0xC6083B9EAAA46238; // (ped, 0, 0) -> i32
    pub const DELETE_INCIDENT: u64 = 0x9551F511A302F0F2; // (i32)
    pub const CLEAR_REGION_COOLDOWN: u64 = 0xA3DD97FFE6B3D281; // (ped, 0)
    pub const CLEAR_WITNESS: u64 = 0x26C0FED09E467C98; // (ped)
    pub const CLEAR_HEAT: u64 = 0x0E31A388B1913533; // (ped, 0)
    pub const REMOVE_SHOCKING: u64 = 0xD546F23B2B85E973; // (0)
    pub const REMOVE_TARGET: u64 = 0xC2735C01B8F8163D; // (ped, ped)
    pub const CLEAR_TASKS: u64 = 0xE9500D321E10C3ED; // (ped, bool)
    pub const CLEAR_TASKS_NOW: u64 = 0x8A0947B3918CD635; // (ped)
    pub const WANDER: u64 = 0xD8B095E444631F88; // (ped, f32, i32)
    pub const MAX_ARMOUR: u64 = 0x9B2B5774602469A3; // (ped, slot) -> f32
    pub const SET_ARMOUR: u64 = 0xD4074D363491668F; // (ped, f32, slot, 0)
    pub const MAX_UNDERWATER: u64 = 0xD7261ADD945BD73A; // (ped, f32)
    pub const UNDERWATER_BREATH: u64 = 0x16CA1E254AE061BD; // (0, f32)
    pub const CLEAR_BLOOD: u64 = 0x5A5BA7E8701DD98A;
    pub const CLEAR_DIRT: u64 = 0x597BAD5A9A7A26AA;
    pub const CLEAR_WET: u64 = 0x255BC181638DF889;
    pub const CLEAR_SWEAT: u64 = 0xEBD9415696ACCF5C;
    pub const GIVE_LOADOUT: u64 = 0x338DA2FB7665FB50; // (ped, hash, 0x066532DD)
    pub const CURRENT_WEAPON: u64 = 0x465FE2ABC5781BB4; // (ped, *u32, 0, 1) -> bool
    pub const WEAPON_DAMAGE: u64 = 0x8260873322470EBB; // (ped, weapon, f32)
    pub const NIGHT_VISION: u64 = 0x2F40D851A5AE175E; // (bool)
    pub const FIRST_PERSON: u64 = 0xF800DCFF50A3EC2B; // (bool)
    pub const STOP_SHAKE: u64 = 0x6F049A061F21BC2D; // (bool)
    pub const MOBILE_RADIO: u64 = 0x04D0F85B323D4C0B; // (ped, bool)
    pub const KNOCK_OFF: u64 = 0xE4B883B7859ACA96; // (ped, bool)
    pub const FUEL: u64 = 0xF8608BD96BB7A1E7; // (vehicle, f32)
    pub const HOTWIRE_1: u64 = 0xE0EF4FFB6A7C23C7; // (vehicle, 0)
    pub const HOTWIRE_2: u64 = 0xEF7185CF3B34C7C6; // (vehicle, 0)
    pub const DOOR_LOCK: u64 = 0xF8A2AA2669087595; // (vehicle, i32)
    pub const CHEAT_POWER: u64 = 0xAD41E5E73182066B; // (vehicle, f32)
    pub const LOCK_ON: u64 = 0x957CF746EDBF17A6; // (vehicle, bool)
    pub const EXPLODE_ON_CONTACT: u64 = 0x12821C6072CDCF5F; // (vehicle, bool)
    pub const GRAVITY: u64 = 0x588ADBCC60B33179; // (vehicle, bool)
    pub const UPGRADE: u64 = 0xF8D9720AB9633C40; // (vehicle, hash)
    pub const TYRES_CAN_BURST: u64 = 0xCAEF901A142F5B16; // (vehicle, bool)
    pub const TC_SET: u64 = 0xDF6B189FEBC2F881; // (hash)
    pub const TC_STRENGTH: u64 = 0x3AB3C0C80248B363; // (f32)
    pub const TC_CLEAR: u64 = 0x29CB6E04F1C0B50D; // ()
    pub const FOW_IS_REVEALED: u64 = 0x7F9AA9034D23A7FB; // (vec3, hash) -> bool
    pub const FOW_REVEAL: u64 = 0xA99134918CCB7BFD; // (vec3, hash)
    pub const REL_BETWEEN: u64 = 0xF1508EDE145A52C5; // (ped, ped) -> i32
    pub const SET_REL_GROUP: u64 = 0x7D62226D37F58B53; // (ped, hash)
    pub const GET_REL_GROUP: u64 = 0x9D26A0FB82422FB7; // (ped) -> hash
    pub const IN_COMBAT: u64 = 0x9959D871B7A60E03; // (ped, ped) -> bool
}

/// The relationship group "Ally": peds in it holster weapons and don't turn hostile.
const ALLY_GROUP: u32 = 0xA448_EF1C;
/// Ped config flags the table sets: footstep noise (inverted), combat, and "can't be knocked off".
const FLAG_FOOTSTEPS: u32 = 0x3D;
const FLAG_COMBAT: u32 = 0xB7;
const FLAG_SEATBELT: u32 = 0x453;
/// The 15 gang factions of the game (relationship group hashes).
const GANGS: [u32; 15] = [
    0x0072A73D, 0x2B2C5C38, 0x6548CAB1, 0xCC7D7358, 0x35ABD691, 0x8C74960F, 0x618CAA60, 0x471C5F65,
    0x701A77A4, 0x7BA5D029, 0x3578AAC7, 0xC43203B9, 0x36E7325F, 0x4BAD542C, 0x96C5C46C,
];
const LOADOUT_ARG: u32 = 0x0665_32DD;
const FOW_HASH: u32 = 0x3654_8962;
/// Fog-of-war cells: a 305 x 305 grid, 128 m apart, from -16384.
const FOW_COLUMNS: u32 = 305;
const FOW_CELLS: u32 = 0x16B59;
const FOW_STEP: f32 = 128.0;
const FOW_MIN: f32 = -16384.0;
const FOW_PER_TICK: u32 = 256;

// ---- Toggle ids ----
const IGNORE: u8 = 0;
const SILENT: u8 = 1;
const INVISIBLE: u8 = 2;
const POLICE_OFF: u8 = 3;
const NO_REPORTS: u8 = 4;
const FRIENDLY: u8 = 5;
const ARMOUR: u8 = 6;
const BREATH: u8 = 7;
const CARRY: u8 = 8;
const DAMAGE: u8 = 9;
const NO_SHAKE: u8 = 10;
const RADIO: u8 = 11;
const FIRST_PERSON: u8 = 12;
const SEATBELT: u8 = 13;
const FUEL: u8 = 14;
const HOTWIRE: u8 = 15;
const ANTILOCK: u8 = 16;
const TYRES: u8 = 17;
const REPAIR: u8 = 18;
const ACCEL: u8 = 19;
const NOGRAV: u8 = 20;
/// Toggles whose effect is set once and stays (no re-apply on the pulse).
const ONCE: u64 = 1 << CARRY | 1 << FIRST_PERSON;

static ON: AtomicU64 = AtomicU64::new(0);
static DAMAGE_X: AtomicU32 = AtomicU32::new(0x4120_0000); // 10.0
static ACCEL_X: AtomicU32 = AtomicU32::new(0x4000_0000); // 2.0
static VISION: AtomicU32 = AtomicU32::new(0);
/// The weapon whose damage the table last raised.
static DAMAGE_WEAPON: AtomicU32 = AtomicU32::new(0);
static REVEAL_AT: AtomicU32 = AtomicU32::new(0);
static REVEALING: AtomicU32 = AtomicU32::new(0);

/// Main-page rows this module adds first: "First person view" and "Unstuck".
pub const MAIN_FPS: usize = 0;
pub const MAIN_UNSTUCK: usize = 7;

// ---- Pages ----
pub const STEALTH: u32 = 20;
pub const PLAYER2: u32 = 21;
pub const VEHICLE2: u32 = 22;
pub const WORLD2: u32 = 23;
pub const TELEPORT: u32 = 24;
pub const CODES: u32 = 25;
const WANTED: u32 = 26;
const LOADOUT: u32 = 27;
const DAMAGE_PAGE: u32 = 28;
const VISION_PAGE: u32 = 29;
const ACCEL_PAGE: u32 = 30;
const UPGRADE_PAGE: u32 = 31;
const HOUR_PAGE: u32 = 32;
const PRESET_PAGE: u32 = 33;

#[derive(Clone, Copy)]
enum Act {
    DropAggro,
    Resurrect,
    Clean,
    Lightning,
    RevealMap,
    Forward(f32),
    SavePosition,
    GoSaved,
    ShowCoords,
}

#[derive(Clone, Copy)]
enum Item {
    Toggle(u8, &'static str, &'static str),
    Action(Act, &'static str, &'static str),
    Sub(u32, &'static str, &'static str),
}

const STEALTH_ITEMS: &[Item] = &[
    Item::Toggle(IGNORE, "Everyone ignores me", "Stealth: nobody reacts to you."),
    Item::Action(Act::DropAggro, "Drop aggro now", "Clears law, witnesses, heat and calms hostile people nearby."),
    Item::Toggle(FRIENDLY, "Friendly gangs", "All 15 gang factions respect you."),
    Item::Toggle(SILENT, "Silent footsteps", "Nobody hears you walk."),
    Item::Toggle(INVISIBLE, "Invisible", "You can't be seen."),
    Item::Toggle(POLICE_OFF, "Police dispatch off", "The police are no longer sent."),
    Item::Toggle(NO_REPORTS, "No crime reports", "Crimes are not reported."),
    Item::Sub(WANTED, "Set wanted level", "Pick 0 to 6 stars."),
];
const PLAYER2_ITEMS: &[Item] = &[
    Item::Action(Act::Resurrect, "Resurrect", "Brings you back if you're dead."),
    Item::Toggle(ARMOUR, "Infinite body armour", "Every worn armour slot stays full."),
    Item::Toggle(BREATH, "Infinite underwater breath", "Never run out of air."),
    Item::Toggle(CARRY, "Carry everything", "No weapon slot limit."),
    Item::Action(Act::Clean, "Clean player", "Blood, dirt, wetness and sweat off."),
    Item::Sub(LOADOUT, "Weapon loadouts", "Equip a ready-made kit."),
    Item::Toggle(DAMAGE, "Weapon damage multiplier", "Your current weapon hits harder."),
    Item::Sub(DAMAGE_PAGE, "Damage multiplier value", "2x to 100x."),
    Item::Sub(VISION_PAGE, "Vision mode", "Night vision and full bright."),
    Item::Toggle(NO_SHAKE, "No camera shake", "Stops the camera from shaking."),
    Item::Toggle(RADIO, "Mobile radio", "Radio while on foot."),
];
const VEHICLE2_ITEMS: &[Item] = &[
    Item::Toggle(SEATBELT, "Seatbelt", "No fly-out, no knock-off."),
    Item::Toggle(FUEL, "Infinite fuel", "The tank stays full."),
    Item::Toggle(HOTWIRE, "Auto-hotwire & unlock", "Every vehicle you enter is open and started."),
    Item::Toggle(ANTILOCK, "Anti-lockon & no explode on contact", "Missiles can't lock on; no blast on contact."),
    Item::Toggle(TYRES, "Bulletproof tyres", "Tyres can't burst."),
    Item::Toggle(REPAIR, "Auto-repair", "Repairs the vehicle every moment it is damaged."),
    Item::Toggle(ACCEL, "Acceleration multiplier", "More pull from the engine."),
    Item::Sub(ACCEL_PAGE, "Acceleration value", "1.5x to 10x."),
    Item::Toggle(NOGRAV, "Vehicle no gravity", "The vehicle floats."),
    Item::Sub(UPGRADE_PAGE, "Install upgrade", "Nitro, bulletproof windows, tint."),
];
const WORLD2_ITEMS: &[Item] = &[
    Item::Sub(HOUR_PAGE, "Set time", "Pick the hour."),
    Item::Action(Act::Lightning, "Force lightning flash", ""),
    Item::Action(Act::RevealMap, "Reveal full map", "Clears the fog of war (takes a few seconds)."),
];
const TELEPORT_ITEMS: &[Item] = &[
    Item::Action(Act::Forward(5.0), "Forward 5 m", ""),
    Item::Action(Act::Forward(10.0), "Forward 10 m", ""),
    Item::Action(Act::Forward(25.0), "Forward 25 m", ""),
    Item::Action(Act::Forward(50.0), "Forward 50 m", ""),
    Item::Action(Act::SavePosition, "Save current position", ""),
    Item::Action(Act::GoSaved, "Teleport to saved position", ""),
    Item::Action(Act::ShowCoords, "Show coordinates", "Shows where you are."),
    Item::Sub(PRESET_PAGE, "Location presets", "Houses, districts, landmarks."),
];

const WANTED_LEVELS: [&str; 7] = ["0 stars (clear)", "1 star", "2 stars", "3 stars", "4 stars", "5 stars", "6 stars"];
const LOADOUTS: [(&str, u32); 12] = [
    ("SWAT Tactical (3 weapons)", 0xF2B974F6),
    ("NOOSE Assault Kit", 0x224DB8CC),
    ("NOOSE Sniper Kit", 0x4B3C2FFD),
    ("NOOSE Shotgun Kit", 0x3D3FB981),
    ("NOOSE SMG Kit", 0x19DA9F71),
    ("Heavy LMG Kit", 0x2D58B65E),
    ("Heavy Sniper Kit", 0x3EEA59B1),
    ("RPG + Rifle Kit", 0x4153E663),
    ("RPG Rocket Squad", 0x232CF73F),
    ("Compact Grenade Launcher", 0x070D745D),
    ("Military Rifle (2 weapons)", 0xF53D963E),
    ("Street Melee Kit", 0x1A0BF2D0),
];
const DAMAGES: [(&str, f32); 5] =
    [("2x damage", 2.0), ("5x damage", 5.0), ("10x damage (default)", 10.0), ("50x (one-shot)", 50.0), ("100x (max)", 100.0)];
const VISIONS: [&str; 5] =
    ["Off", "Tactical night vision (filter)", "Night vision grade (filter)", "Full bright (+2 EV)", "Native night vision"];
const VISION_HASHES: [u32; 3] = [0x8655EAC1, 0x8074D52B, 0x44219129];
const ACCELS: [(&str, f32); 5] =
    [("1.5x (mild)", 1.5), ("2x (default)", 2.0), ("3x (strong)", 3.0), ("5x (extreme)", 5.0), ("10x (max)", 10.0)];
const UPGRADES: [(&str, u32); 4] = [
    ("Nitro boost kit A", 0x1B6F6504),
    ("Nitro boost kit B", 0x587B20F4),
    ("Bulletproof windows", 0xB8F23806),
    ("Blackout window tint", 0xA4BAA01B),
];
const PRESETS: [(&str, [f32; 3]); 25] = [
    ("Jason's Keys house (Key Lento)", [-2349.55, -5535.81, 7.1]),
    ("Bayside Apartments (Vice City)", [-383.37, 1343.63, 5.45]),
    ("Pegassi Residences (penthouse)", [-12.13, -913.2, 185.37]),
    ("Pegassi rooftop gym", [-9.59, -952.46, 198.38]),
    ("Starlet Motel (Kelly County)", [-5339.51, 3505.03, 67.0]),
    ("Watson Bay safehouse", [-4581.84, -2945.18, 2.4]),
    ("Y Hotel (Ocean Beach)", [1960.78, 1572.1, 4.5]),
    ("Vice City - Downtown", [-914.2, 90.51, 2.9]),
    ("Vice Beach / Ocean Beach", [1916.43, 575.27, 3.5]),
    ("Starfish Island", [590.47, 520.64, 3.0]),
    ("Little Cuba", [-1211.92, -262.74, 14.9]),
    ("Vice City Intl Airport (VCIA)", [-2336.67, -764.08, 10.1]),
    ("Port Gellhorn - Downtown", [-6359.52, 3589.42, 8.0]),
    ("Ambrosia - Town Center", [-3297.92, 4247.76, 31.5]),
    ("Mount Kalaga Peak (280 m)", [-4252.31, 6547.13, 279.87]),
    ("Leonida State Prison", [-5140.81, 1631.15, 26.06]),
    ("Vice City Casino", [-107.99, 3137.2, 3.0]),
    ("NINE1NINE Nightclub", [-668.68, 473.12, 4.5]),
    ("National Coast Guard base", [-7542.88, 2011.48, 2.9]),
    ("IAA black site", [-5707.83, -1637.76, 5.3]),
    ("Presidential bunker", [131.6, 5293.23, 3.45]),
    ("Underwater research facility", [-8783.44, -6748.31, -33.6]),
    ("Phil's Ammu-Nation", [-1790.53, -2473.66, 5.1]),
    ("Pay 'n' Spray (Downtown VC)", [-631.64, -254.33, 3.7]),
    ("Muscle Sands beach gym", [2016.78, 404.53, 4.8]),
];
const KEYPADS: [(&str, &str); 21] = [
    ("Blanc & Giroux", "1632"),
    ("Brian's Lockup", "7700"),
    ("Brian's Rent Keypad", "0420"),
    ("Burg Facility #1", "80085"),
    ("Casa de Empeno", "1680"),
    ("Covgari", "0502"),
    ("Crosstown PD Lot", "5270"),
    ("Donovan Banks & Co.", "0104"),
    ("Fleeca Ocean Beach", "9283"),
    ("ICEGEM Jewelry", "2532"),
    ("Kowalski", "1282"),
    ("La Perle Laptop Clue", "92665"),
    ("Nancy's House Garage", "6156"),
    ("Richardson Jewelry", "6815"),
    ("Rococo Rich", "5853"),
    ("Roval Jewelry", "7256"),
    ("ShoreFront Ambrosia", "7468"),
    ("ShoreFront Downtown", "3101"),
    ("ShoreFront Ocean Beach", "0161"),
    ("Skala", "2407"),
    ("Tyson Kowalski Safe", "7869"),
];

// ---- Calling the game ----

fn call(g: &Game<'_>, hash: u64, a: &Args, slots: u32) -> Option<commands::Results> {
    // SAFETY: every call site passes the arguments the table passes for that command.
    unsafe { g.call_by_hash(hash, a, slots) }
}

fn me(g: &Game<'_>) -> Option<ScriptHandle> {
    let h = commands::player_ped(g);
    (!h.is_none()).then_some(h)
}

fn my_vehicle(g: &Game<'_>) -> Option<ScriptHandle> {
    g.player().ok()?.vehicle().ok()??.handle().ok()
}

fn ped_bool(g: &Game<'_>, hash: u64, v: bool) {
    if let Some(h) = me(g) {
        let mut a = Args::new();
        a.handle(h).bool(v);
        call(g, hash, &a, 0);
    }
}

fn ped_only(g: &Game<'_>, hash: u64) {
    if let Some(h) = me(g) {
        let mut a = Args::new();
        a.handle(h);
        call(g, hash, &a, 0);
    }
}

fn veh_bool(g: &Game<'_>, hash: u64, v: bool) {
    if let Some(h) = my_vehicle(g) {
        let mut a = Args::new();
        a.handle(h).bool(v);
        call(g, hash, &a, 0);
    }
}

fn veh_f32(g: &Game<'_>, hash: u64, v: f32) {
    if let Some(h) = my_vehicle(g) {
        let mut a = Args::new();
        a.handle(h).f32(v);
        call(g, hash, &a, 0);
    }
}

fn flag(g: &Game<'_>, f: u32, on: bool) {
    if let Ok(p) = g.player() {
        let _ = p.set_config_flag(f, on);
    }
}

fn is_on(id: u8) -> bool {
    ON.load(Relaxed) & (1 << id) != 0
}

/// Applies (or lifts) one toggle's effect.
fn apply(g: &Game<'_>, id: u8, on: bool) {
    match id {
        IGNORE => ped_bool(g, n::IGNORE_ALL, on),
        SILENT => flag(g, FLAG_FOOTSTEPS, !on),
        INVISIBLE => ped_bool(g, n::SET_VISIBLE, !on),
        POLICE_OFF => {
            let mut a = Args::new();
            a.bool(on);
            call(g, n::POLICE_OFF, &a, 0);
        }
        NO_REPORTS => {
            let mut a = Args::new();
            a.bool(on);
            call(g, n::NO_REPORTS, &a, 0);
        }
        FRIENDLY => {
            if on {
                befriend_gangs(g);
            }
        }
        ARMOUR => {
            if on {
                fill_armour(g);
            }
        }
        BREATH => {
            if let Some(h) = me(g) {
                let mut a = Args::new();
                a.handle(h).f32(if on { 99999.0 } else { -1.0 });
                call(g, n::MAX_UNDERWATER, &a, 0);
                if on {
                    let mut a = Args::new();
                    a.u64(0).f32(100.0);
                    call(g, n::UNDERWATER_BREATH, &a, 0);
                }
            }
        }
        CARRY => {
            if let Ok(p) = g.player() {
                let _ = p.set_weapon_slot_limit(!on);
            }
        }
        DAMAGE => damage_weapon(g, on),
        NO_SHAKE => {
            let mut a = Args::new();
            a.bool(on);
            call(g, n::STOP_SHAKE, &a, 0);
        }
        RADIO => ped_bool(g, n::MOBILE_RADIO, on),
        FIRST_PERSON => {
            let mut a = Args::new();
            a.bool(on);
            call(g, n::FIRST_PERSON, &a, 0);
        }
        SEATBELT => {
            flag(g, FLAG_SEATBELT, on);
            ped_bool(g, n::KNOCK_OFF, on);
        }
        FUEL => {
            if on {
                veh_f32(g, n::FUEL, 1.0);
            }
        }
        HOTWIRE => {
            if on {
                if let Some(h) = my_vehicle(g) {
                    for hash in [n::HOTWIRE_1, n::HOTWIRE_2] {
                        let mut a = Args::new();
                        a.handle(h).bool(false);
                        call(g, hash, &a, 0);
                    }
                    let mut a = Args::new();
                    a.handle(h).i32(1);
                    call(g, n::DOOR_LOCK, &a, 0);
                }
            }
        }
        ANTILOCK => {
            veh_bool(g, n::LOCK_ON, !on);
            veh_bool(g, n::EXPLODE_ON_CONTACT, !on);
        }
        TYRES => veh_bool(g, n::TYRES_CAN_BURST, !on),
        REPAIR => {
            if on {
                if let Ok(p) = g.player() {
                    if let Ok(Some(v)) = p.vehicle() {
                        let _ = v.repair();
                    }
                }
            }
        }
        ACCEL => veh_f32(g, n::CHEAT_POWER, if on { f32::from_bits(ACCEL_X.load(Relaxed)) } else { 1.0 }),
        NOGRAV => veh_bool(g, n::GRAVITY, !on),
        _ => {}
    }
}

/// The current weapon's damage: raised while on; put back when the weapon changes or it is off.
fn damage_weapon(g: &Game<'_>, on: bool) {
    let Some(h) = me(g) else { return };
    let set = |w: u32, x: f32| {
        let mut a = Args::new();
        a.handle(h).u32(w).f32(x);
        call(g, n::WEAPON_DAMAGE, &a, 0);
    };
    let last = DAMAGE_WEAPON.load(Relaxed);
    if !on {
        if last != 0 {
            set(last, 1.0);
            DAMAGE_WEAPON.store(0, Relaxed);
        }
        return;
    }
    let mut w: u32 = 0;
    let mut a = Args::new();
    a.handle(h).ptr(&mut w as *mut u32).u64(0).u64(1);
    if call(g, n::CURRENT_WEAPON, &a, 1).is_none() {
        return;
    }
    if last != 0 && last != w {
        set(last, 1.0);
    }
    if w != 0 {
        let x = f32::from_bits(DAMAGE_X.load(Relaxed)).clamp(1.0, 100.0);
        set(w, x);
        DAMAGE_WEAPON.store(w, Relaxed);
    }
}

fn fill_armour(g: &Game<'_>) {
    let Some(h) = me(g) else { return };
    for slot in 0..6u32 {
        let mut a = Args::new();
        a.handle(h).u32(slot);
        let Some(r) = call(g, n::MAX_ARMOUR, &a, 1) else { return };
        let max = r.f32();
        if max != 0.0 {
            let mut a = Args::new();
            a.handle(h).f32(max).u32(slot).u64(0);
            call(g, n::SET_ARMOUR, &a, 0);
        }
    }
}

/// People of the gang factions near you are put in the Ally group and stop fighting.
fn befriend_gangs(g: &Game<'_>) {
    let Ok(peds) = g.nearby_peds(150.0) else { return };
    for p in peds {
        let Ok(h) = p.handle() else { continue };
        let mut a = Args::new();
        a.handle(h);
        let Some(r) = call(g, n::GET_REL_GROUP, &a, 1) else { return };
        if GANGS.contains(&r.u32()) {
            let _ = p.set_config_flag(FLAG_COMBAT, false);
            let mut a = Args::new();
            a.handle(h).u32(ALLY_GROUP);
            call(g, n::SET_REL_GROUP, &a, 0);
        }
    }
}

/// Clears the law, witnesses, heat and shocking events, then calms hostile people within 90 m.
fn drop_aggro(g: &Game<'_>) -> Result<()> {
    let Some(h) = me(g) else { return Ok(()) };
    let _ = g.player()?.clear_wanted_level();
    let mut a = Args::new();
    a.handle(h).u64(0).u64(0);
    if let Some(r) = call(g, n::LAW_INCIDENT_ID, &a, 1) {
        let id = r.i32();
        if id >= 0 {
            let mut a = Args::new();
            a.i32(id);
            call(g, n::DELETE_INCIDENT, &a, 0);
        }
    }
    let mut a = Args::new();
    a.handle(h).u64(0);
    call(g, n::CLEAR_REGION_COOLDOWN, &a, 0);
    ped_only(g, n::CLEAR_WITNESS);
    let mut a = Args::new();
    a.handle(h).u64(0);
    call(g, n::CLEAR_HEAT, &a, 0);
    let mut a = Args::new();
    a.u64(0);
    call(g, n::REMOVE_SHOCKING, &a, 0);

    for p in g.nearby_peds(90.0)? {
        if p.death_state().map_or(true, |d| d.is_dead()) {
            continue;
        }
        let Ok(o) = p.handle() else { continue };
        if o == h {
            continue;
        }
        let mut a = Args::new();
        a.handle(o).handle(h);
        let hostile = call(g, n::REL_BETWEEN, &a, 1).map_or(false, |r| r.i32() >= 3);
        let fighting = call(g, n::IN_COMBAT, &a, 1).map_or(false, |r| r.bool());
        if !(hostile || fighting) {
            continue;
        }
        let _ = p.set_config_flag(FLAG_COMBAT, false);
        let mut a = Args::new();
        a.handle(o).u32(ALLY_GROUP);
        call(g, n::SET_REL_GROUP, &a, 0);
        let mut a = Args::new();
        a.handle(o).handle(h);
        call(g, n::REMOVE_TARGET, &a, 0);
        if p.vehicle().ok().flatten().is_some() {
            let mut a = Args::new();
            a.handle(o).bool(false);
            call(g, n::CLEAR_TASKS, &a, 0);
        } else {
            let mut a = Args::new();
            a.handle(o);
            call(g, n::CLEAR_TASKS_NOW, &a, 0);
            let mut a = Args::new();
            a.handle(o).f32(10.0).u64(10);
            call(g, n::WANDER, &a, 0);
        }
    }
    Ok(())
}

/// Frees a player who can't move: stops every task, leaves (and removes) a vehicle that holds
/// them, gives back their own model, movement and balance, and sets them down a little higher.
/// After a vehicle spawn: the same release as "Unstuck", but the vehicle and the player's
/// character are kept.
pub fn unstuck_after_spawn(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    ped_only(g, n::CLEAR_TASKS_NOW);
    let _ = me.set_can_ragdoll(true);
    let _ = me.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    Ok(())
}

fn unstuck(g: &Game<'_>) -> Result<()> {
    if g.player_model_changed() {
        let _ = g.restore_player_model();
    }
    let me = g.player()?;
    let in_car = me.vehicle().ok().flatten();
    ped_only(g, n::CLEAR_TASKS_NOW);
    let _ = me.set_can_ragdoll(true);
    let _ = me.set_velocity(Vec3::new(0.0, 0.0, 0.0));
    if let Some(v) = in_car {
        // Still held by it after the tasks are cleared: remove the vehicle.
        let pos = me.position()?;
        let _ = me.teleport(Vec3::new(pos.x, pos.y, pos.z + 1.0));
        if me.vehicle().ok().flatten().is_some() {
            let _ = v.delete();
        }
    } else {
        let pos = me.position()?;
        let _ = me.teleport(Vec3::new(pos.x, pos.y, pos.z + 0.5));
    }
    say(g, "Unstuck");
    Ok(())
}

fn clean(g: &Game<'_>) {
    for hash in [n::CLEAR_BLOOD, n::CLEAR_DIRT, n::CLEAR_WET, n::CLEAR_SWEAT] {
        ped_only(g, hash);
    }
}

fn set_vision(g: &Game<'_>, mode: u32) {
    VISION.store(mode, Relaxed);
    let mut a = Args::new();
    a.bool(mode == 4);
    call(g, n::NIGHT_VISION, &a, 0);
    match mode {
        1..=3 => {
            let mut a = Args::new();
            a.u32(VISION_HASHES[mode as usize - 1]);
            call(g, n::TC_SET, &a, 0);
            let mut a = Args::new();
            a.f32(1.0);
            call(g, n::TC_STRENGTH, &a, 0);
        }
        _ => {
            call(g, n::TC_CLEAR, &Args::new(), 0);
        }
    }
}

/// One slice of the fog-of-war reveal.
fn reveal_step(g: &Game<'_>) -> Flow {
    let mut i = REVEAL_AT.load(Relaxed);
    let end = (i + FOW_PER_TICK).min(FOW_CELLS);
    while i < end {
        let x = (i % FOW_COLUMNS) as f32 * FOW_STEP + FOW_MIN;
        let y = (i / FOW_COLUMNS) as f32 * FOW_STEP + FOW_MIN;
        let at = Vec3::new(x, y, 0.0);
        let mut a = Args::new();
        a.vec3(at).u32(FOW_HASH);
        let seen = call(g, n::FOW_IS_REVEALED, &a, 1).map_or(true, |r| r.bool());
        if !seen {
            call(g, n::FOW_REVEAL, &a, 0);
        }
        i += 1;
    }
    REVEAL_AT.store(i, Relaxed);
    if i >= FOW_CELLS {
        REVEALING.store(0, Relaxed);
        let _ = g.notify("Map revealed");
        Flow::Stop
    } else {
        Flow::Continue
    }
}

// ---- The menu side ----

/// The state of the table's cheats in the menu.
#[derive(Default)]
pub struct Cheats {
    pulse: Option<TaskId>,
    saved: Option<Vec3>,
}

fn say(g: &Game<'_>, msg: &str) {
    zrox::log!("{msg}");
    let _ = g.notify(msg);
}

impl Cheats {
    /// The first row of the main page.
    pub fn fps_row() -> Row {
        Row::toggle("First person view", is_on(FIRST_PERSON)).description("Forces the first person camera.")
    }

    /// The rows this module adds to the main page, in order (after the trainer's own).
    pub fn main_rows() -> Vec<Row> {
        alloc::vec![
            Row::action("Unstuck").description("Frees you if you can't move: clears tasks, leaves a stuck vehicle, resets the player."),
            Row::submenu("Stealth & Police").description("Ignored by everyone, police off, friendly gangs, wanted level."),
            Row::submenu("Player extras").description("Armour, breath, loadouts, damage, vision, camera."),
            Row::submenu("Vehicle extras").description("Fuel, hotwire, tyres, acceleration, no gravity, upgrades."),
            Row::submenu("World extras").description("Set time, lightning, reveal the map."),
            Row::submenu("Teleport").description("Forward, saved position, location presets."),
            Row::submenu("Safe codes").description("Keypad and safe codes."),
        ]
    }

    /// Main page rows added by `main_rows`: the page each opens.
    const MAIN_PAGES: [u32; 6] = [STEALTH, PLAYER2, VEHICLE2, WORLD2, TELEPORT, CODES];

    /// Opens the page for the main-page row `offset` (0 = first of `main_rows`).
    pub fn open_from_main(&mut self, g: &Game<'_>, menu: &mut Menu, offset: usize) {
        if let Some(&page) = Self::MAIN_PAGES.get(offset) {
            menu.push(self.page(g, page));
        }
    }

    fn items(page: u32) -> Option<&'static [Item]> {
        match page {
            STEALTH => Some(STEALTH_ITEMS),
            PLAYER2 => Some(PLAYER2_ITEMS),
            VEHICLE2 => Some(VEHICLE2_ITEMS),
            WORLD2 => Some(WORLD2_ITEMS),
            TELEPORT => Some(TELEPORT_ITEMS),
            _ => None,
        }
    }

    fn title(page: u32) -> &'static str {
        match page {
            STEALTH => "Stealth & Police",
            PLAYER2 => "Player extras",
            VEHICLE2 => "Vehicle extras",
            WORLD2 => "World extras",
            TELEPORT => "Teleport",
            CODES => "Safe codes",
            WANTED => "Wanted level",
            LOADOUT => "Weapon loadouts",
            DAMAGE_PAGE => "Damage multiplier",
            VISION_PAGE => "Vision mode",
            ACCEL_PAGE => "Acceleration",
            UPGRADE_PAGE => "Install upgrade",
            HOUR_PAGE => "Set time",
            _ => "Location presets",
        }
    }

    fn page(&self, _g: &Game<'_>, page: u32) -> Page {
        let rows: Vec<Row> = match Self::items(page) {
            Some(items) => items
                .iter()
                .map(|it| match *it {
                    Item::Toggle(id, name, d) => Row::toggle(name, is_on(id)).description(d),
                    Item::Action(_, name, d) => Row::action(name).description(d),
                    Item::Sub(_, name, d) => Row::submenu(name).description(d),
                })
                .collect(),
            None => match page {
                CODES => KEYPADS.iter().map(|(n, c)| Row::action(*n).detail(*c)).collect(),
                WANTED => WANTED_LEVELS.iter().map(|n| Row::action(*n)).collect(),
                LOADOUT => LOADOUTS.iter().map(|(n, _)| Row::action(*n)).collect(),
                DAMAGE_PAGE => DAMAGES.iter().map(|(n, _)| Row::action(*n)).collect(),
                VISION_PAGE => VISIONS.iter().map(|n| Row::action(*n)).collect(),
                ACCEL_PAGE => ACCELS.iter().map(|(n, _)| Row::action(*n)).collect(),
                UPGRADE_PAGE => UPGRADES.iter().map(|(n, _)| Row::action(*n)).collect(),
                HOUR_PAGE => (0..24u32).map(|h| Row::action(alloc::format!("{h:02}:00"))).collect(),
                _ => PRESETS.iter().map(|(n, _)| Row::action(*n)).collect(),
            },
        };
        Page::new(page, Self::title(page), rows)
    }

    /// Handles an event of this module's pages; `Ok(true)` if it was one.
    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
        match *event {
            Event::Selected { page: 0, row: MAIN_UNSTUCK } => {
                unstuck(g)?;
                Ok(true)
            }
            Event::Toggled { page: 0, row: MAIN_FPS, on } => {
                self.set(g, FIRST_PERSON, on);
                say(g, &alloc::format!("First person view: {}", if on { "on" } else { "off" }));
                Ok(true)
            }
            Event::Toggled { page, row, on } => {
                let Some(Item::Toggle(id, name, _)) = Self::items(page).and_then(|i| i.get(row)).copied() else {
                    return Ok(false);
                };
                self.set(g, id, on);
                say(g, &alloc::format!("{name}: {}", if on { "on" } else { "off" }));
                Ok(true)
            }
            Event::Selected { page, row } => {
                if let Some(items) = Self::items(page) {
                    match items.get(row).copied() {
                        Some(Item::Sub(next, _, _)) => menu.push(self.page(g, next)),
                        Some(Item::Action(act, _, _)) => self.act(g, act)?,
                        _ => {}
                    }
                    return Ok(true);
                }
                self.choose(g, page, row)
            }
            _ => Ok(false),
        }
    }

    /// A pick on one of the choice pages.
    fn choose(&mut self, g: &Game<'_>, page: u32, row: usize) -> Result<bool> {
        match page {
            WANTED => {
                let me = g.player()?;
                if row == 0 {
                    me.clear_wanted_level()?;
                } else {
                    me.set_wanted_level(row as u32)?;
                }
                let got = me.wanted_level()?;
                if got as usize == row {
                    say(g, &alloc::format!("Wanted level: {}", WANTED_LEVELS[row.min(6)]));
                } else {
                    say(g, &alloc::format!("Wanted level: asked {row}, the game applied {got}"));
                }
            }
            LOADOUT => {
                if let (Some(h), Some(&(name, hash))) = (me(g), LOADOUTS.get(row)) {
                    let mut a = Args::new();
                    a.handle(h).u32(hash).u32(LOADOUT_ARG);
                    call(g, n::GIVE_LOADOUT, &a, 0);
                    say(g, name);
                }
            }
            DAMAGE_PAGE => {
                if let Some(&(name, x)) = DAMAGES.get(row) {
                    DAMAGE_X.store(x.to_bits(), Relaxed);
                    if is_on(DAMAGE) {
                        damage_weapon(g, true);
                    }
                    say(g, name);
                }
            }
            VISION_PAGE => {
                if row < VISIONS.len() {
                    set_vision(g, row as u32);
                    say(g, VISIONS[row]);
                }
            }
            ACCEL_PAGE => {
                if let Some(&(name, x)) = ACCELS.get(row) {
                    ACCEL_X.store(x.to_bits(), Relaxed);
                    if is_on(ACCEL) {
                        apply(g, ACCEL, true);
                    }
                    say(g, name);
                }
            }
            UPGRADE_PAGE => {
                if let (Some(v), Some(&(name, hash))) = (my_vehicle(g), UPGRADES.get(row)) {
                    let mut a = Args::new();
                    a.handle(v).u32(hash);
                    call(g, n::UPGRADE, &a, 0);
                    say(g, name);
                } else {
                    say(g, "You're not in a vehicle");
                }
            }
            HOUR_PAGE => {
                g.set_clock(row as u32, 0)?;
                say(g, &alloc::format!("Time: {row:02}:00"));
            }
            PRESET_PAGE => {
                if let Some(&(name, [x, y, z])) = PRESETS.get(row) {
                    g.player()?.teleport(Vec3::new(x, y, z))?;
                    say(g, &alloc::format!("Teleported: {name}"));
                }
            }
            CODES => {}
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn act(&mut self, g: &Game<'_>, act: Act) -> Result<()> {
        match act {
            Act::DropAggro => {
                drop_aggro(g)?;
                say(g, "Aggro dropped");
            }
            Act::Resurrect => {
                g.player()?.resurrect()?;
                say(g, "Resurrected");
            }
            Act::Clean => {
                clean(g);
                say(g, "Clean");
            }
            Act::Lightning => g.lightning_flash(),
            Act::RevealMap => {
                if REVEALING.swap(1, Relaxed) == 0 {
                    REVEAL_AT.store(0, Relaxed);
                    say(g, "Revealing the map...");
                    g.every(100, |g| Ok(reveal_step(g)));
                }
            }
            Act::Forward(m) => {
                let me = g.player()?;
                me.teleport(me.ahead(m)?)?;
            }
            Act::SavePosition => {
                let p = g.player()?.position()?;
                self.saved = Some(p);
                say(g, &alloc::format!("Saved {:.1} {:.1} {:.1}", p.x, p.y, p.z));
            }
            Act::GoSaved => match self.saved {
                Some(p) => {
                    g.player()?.teleport(p)?;
                    say(g, "Teleported to the saved position");
                }
                None => say(g, "No saved position yet"),
            },
            Act::ShowCoords => {
                let p = g.player()?.position()?;
                let s: String = alloc::format!("X {:.1}  Y {:.1}  Z {:.1}", p.x, p.y, p.z);
                say(g, &s);
            }
        }
        Ok(())
    }

    /// Turns one toggle on or off and keeps the pulse running while any is on.
    fn set(&mut self, g: &Game<'_>, id: u8, on: bool) {
        if on {
            ON.fetch_or(1 << id, Relaxed);
        } else {
            ON.fetch_and(!(1 << id), Relaxed);
        }
        apply(g, id, on);
        let any = ON.load(Relaxed) & !ONCE != 0;
        match (any, self.pulse) {
            (true, None) => {
                self.pulse = Some(g.every(500, |g| {
                    pulse(g);
                    Ok(Flow::Continue)
                }));
            }
            (false, Some(id)) => {
                g.cancel(id);
                self.pulse = None;
            }
            _ => {}
        }
    }
}

/// Re-applies every toggle that is on (the game drops these on a new ped, a new vehicle, a reload).
fn pulse(g: &Game<'_>) {
    let on = ON.load(Relaxed);
    for id in 0..=NOGRAV {
        if on & (1 << id) != 0 && ONCE & (1 << id) == 0 {
            apply(g, id, true);
        }
    }
}

/// Unload: lift everything that is on.
pub fn unload(g: &Game<'_>) {
    let on = ON.swap(0, Relaxed);
    for id in 0..=NOGRAV {
        if on & (1 << id) != 0 {
            apply(g, id, false);
        }
    }
    if VISION.swap(0, Relaxed) != 0 {
        set_vision(g, 0);
    }
}
