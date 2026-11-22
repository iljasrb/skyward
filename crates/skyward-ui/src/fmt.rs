use crate::app::{
    BackupRefusal, Data, EraseStop, FileKind, FileRow, ItemEnd, MountFailure, Part, PartKind, PartStop, Place, Source, TermEnd, BACKUP_PARTS,
    TIME_ZONES,
};
use crate::lang::{Lang, Text};
use crate::strings::*;
use jiff::civil::DateTime;
pub use jiff::tz::TimeZone;
use jiff::Timestamp;
use skyward_info::{Battery, Charge, Cpu, PatchLevel, Storage};
use skyward_install::ota::Trouble;
use skyward_install::{Downgrade, Failure, ImageKind, Place as FlashPlace, Ramdisk, Refusal, Target as FlashTarget};
use skyward_net::download::Failure as DownloadFailure;
use skyward_net::reach::Reach;
use skyward_net::github::Unanswered;
use skyward_net::supplicant::Security;
use skyward_net::wlan::{Bands, Joined, Power, Stage as WlanStage, Wlan};
use skyward_vab::{Hold, Slot, SnapshotState, Standing};
use std::sync::OnceLock;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Marketed RAM size: the smallest standard module size that holds `MemTotal`.
pub fn ram(kib: u64) -> String {
    const SIZES: [f64; 16] = [1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 18.0, 20.0, 24.0, 32.0, 48.0, 64.0];
    let gib = kib as f64 / (1024.0 * 1024.0);
    let size = SIZES.iter().copied().find(|&s| s >= gib).unwrap_or(gib.ceil());
    format!("{size:.1} GB")
}

/// Marketed storage size in GB: the smallest power of two (in GiB) that holds
/// the userdata partition.
pub fn capacity_gb(total: u64) -> u64 {
    let gib = total as f64 / GIB;
    let mut gb = 8;
    while (gb as f64) < gib {
        gb *= 2;
    }
    gb
}

pub fn capacity(total: u64) -> String {
    match capacity_gb(total) {
        gb if gb >= 1024 => format!("{}TB", gb / 1024),
        gb => format!("{gb}GB"),
    }
}

pub fn gb(bytes: u64) -> String {
    format!("{:.1}GB", bytes as f64 / 1e9)
}

/// `used/total` as the stock settings count it: everything that is not free
/// is used, against the marketed size.
pub fn storage_used(s: &Storage) -> Option<String> {
    let free = s.free?;
    let used = capacity_gb(s.total) as f64 - free as f64 / 1e9;
    Some(format!("{used:.1}GB/{}", capacity(s.total)))
}

/// `Octa-core, up to 3.19GHz`, `Octa-core, up to 3.19GHz`
pub fn cpu(_l: Lang, c: &Cpu) -> String {
    let cores = match c.cores {
        1 => "Single-core".into(),
        2 => "Dual-core".into(),
        4 => "Quad-core".into(),
        6 => "Hexa-core".into(),
        8 => "Octa-core".into(),
        n => format!("{n}-core"),
    };
    match c.max_khz {
        Some(khz) => {
            let ghz = format!("{:.2}", khz as f64 / 1e6);
            crate::t!(S_UP_TO_GHZ, cores = cores, ghz = ghz)
        }
        None => cores,
    }
}

/// A marketing name laid out the way the stock settings stack it in large
/// type: an edition credit ("by Leica") starts its own line.
pub fn model_lines(name: &str) -> String {
    name.replacen(" by ", "\nby ", 1)
}

pub fn panel((w, h): (u32, u32)) -> String {
    format!("{} x {}", w.max(h), w.min(h))
}

pub fn inches(d: f32) -> String {
    format!("{d}″")
}

pub fn mah(uah: u64) -> String {
    format!("{}mAh", uah / 1000)
}

pub fn charge(_l: Lang, c: Charge) -> &'static str {
    match c {
        Charge::Charging => S_CHARGING,
        Charge::Discharging | Charge::NotCharging => S_NOT_CHARGING,
        Charge::Full => S_FULL,
        Charge::Unknown => S_UNKNOWN,
    }
}

/// `74% · Charging`
pub fn level(l: Lang, b: &Battery) -> String {
    format!("{}% · {}", b.level, charge(l, b.charge))
}

pub fn celsius(tenths: i32) -> String {
    format!("{}°C", degrees(tenths))
}

/// A temperature given in tenths of a degree, to the tenth: `35.2`.
pub fn degrees(tenths: i32) -> String {
    format!("{:.1}", tenths as f64 / 10.0)
}

pub fn volts(uv: u64) -> String {
    format!("{:.2}V", uv as f64 / 1e6)
}

/// The kernel's battery health in the language; a state it does not list
/// shows as reported.
pub fn health(_l: Lang, h: &str) -> String {
    let text = match h {
        "Good" => S_GOOD,
        "Overheat" | "Hot" => S_OVERHEATED,
        "Warm" => S_WARM,
        "Cool" => S_COOL,
        "Cold" => S_COLD,
        "Dead" => S_DEAD,
        "Over voltage" => S_OVER_VOLTAGE,
        "Over current" => S_OVER_CURRENT,
        "Unspecified failure" => S_FAILURE,
        "Calibration required" => S_NEEDS_CALIBRATION,
        "No battery" => S_NO_BATTERY,
        "Unknown" => S_UNKNOWN,
        other => return other.to_string(),
    };
    text.to_string()
}

/// Health and remaining capacity against design, e.g. `Good · 93% of design capacity`.
pub fn wear(l: Lang, b: &Battery) -> Option<String> {
    let state = b.health.as_deref().map(|h| health(l, h));
    let left = match (b.full, b.design) {
        (Some(full), Some(design)) if design > 0 => {
            let share = (full * 100 + design / 2) / design;
            Some(crate::t!(S_MAXIMUM_CAPACITY, share = share))
        }
        _ => None,
    };
    match (state, left) {
        (Some(s), Some(l)) => Some(format!("{s} · {l}")),
        (s, l) => s.or(l),
    }
}

pub fn android(l: Lang, release: &str, patch_level: Option<&PatchLevel>) -> String {
    match patch_level {
        Some(p) => {
            let date = patch(l, p);
            crate::t!(S_ANDROID_SECURITY_UPDATE, release = release, date = date)
        }
        None => release.to_string(),
    }
}

pub fn verified(_l: Lang, state: &str) -> String {
    let text = match state {
        "green" => S_GREEN_VERIFIED_WITH_THE_OFFICIAL_KEY,
        "yellow" => S_YELLOW_VERIFIED_WITH_A_CUSTOM_KEY,
        "orange" => S_ORANGE_UNLOCKED_SO_THE_SYSTEM_ISNT_VERIFIED,
        "red" => S_RED_VERIFICATION_FAILED,
        other => return other.to_string(),
    };
    text.to_string()
}

pub fn snapshot(_l: Lang, s: &SnapshotState) -> &'static str {
    match s {
        SnapshotState::None => S_NO_UPDATE_WAITING_TO_MERGE,
        SnapshotState::Snapshotted => S_UPDATE_WRITTEN_WAITING_TO_MERGE,
        SnapshotState::Merging => S_MERGING_THE_UPDATE,
        SnapshotState::MergeFailed => S_THE_UPDATE_FAILED_TO_MERGE,
        SnapshotState::Unknown => S_COULDNT_READ_THE_UPDATES_STATUS,
    }
}

/// Why super is off limits while an update is in flight; `None` when it is not.
pub fn snapshot_note(_l: Lang, s: &SnapshotState) -> Option<&'static str> {
    let text = match s {
        SnapshotState::None => return None,
        SnapshotState::Snapshotted | SnapshotState::Merging => {
            S_PARTITIONS_IN_SUPER_ARENT_FLASHED_UNTIL_THE_UPDATE_MERGES
        }
        SnapshotState::MergeFailed => S_PARTITIONS_IN_SUPER_ARENT_FLASHED_UNTIL_THE_SYSTEM_DEALS_WITH_THE_UPDATE,
        SnapshotState::Unknown => S_PARTITIONS_IN_SUPER_ARENT_FLASHED_UNTIL_THE_UPDATES_STATUS_CAN_BE_READ,
    };
    Some(text)
}

/// The home page's warning of a battery too low to install on: how low it
/// is, and what installing waits for.
pub fn battery_low(_l: Lang, level: u8, charging: bool) -> (String, String) {
    let least = skyward_install::least_charge(charging);
    (
        crate::t!(S_BATTERY_AT, level = level),
        crate::t!(S_CHARGE_IT_PAST_TO_INSTALL, least = least),
    )
}

/// The home page's word that the phone restarts from the slot it does not
/// run from now.
pub fn next_boot(_l: Lang, next: Slot, now: Slot) -> (String, String) {
    let (next, now) = (next.letter(), now.letter());
    (
        crate::t!(S_RESTARTS_FROM_SLOT, next = next),
        crate::t!(S_RUNNING_FROM_SLOT_NOW, now = now),
    )
}

/// Why the slot to start next stays as an update in flight set it; `None`
/// when none is.
pub fn snapshot_slot_note(_l: Lang, s: &SnapshotState) -> Option<&'static str> {
    let text = match s {
        SnapshotState::None => return None,
        SnapshotState::Snapshotted | SnapshotState::Merging => {
            S_THE_BOOT_SLOT_ISNT_SWITCHED_UNTIL_THE_UPDATE_MERGES
        }
        SnapshotState::MergeFailed => {
            S_THE_BOOT_SLOT_ISNT_SWITCHED_UNTIL_THE_SYSTEM_DEALS_WITH_THE_UPDATE
        }
        SnapshotState::Unknown => {
            S_THE_BOOT_SLOT_ISNT_SWITCHED_UNTIL_THE_UPDATES_STATUS_CAN_BE_READ
        }
    };
    Some(text)
}

/// What the recovery says as it starts, of a switch between the systems
/// that a restart or a loss of power cut off: finished, or why not.
pub fn switch_resumed(_l: Lang) -> &'static str {
    S_THE_SWITCH_OF_SYSTEMS_CUT_OFF_LAST_TIME_IS_FINISHED
}

pub fn switch_unfinished(_l: Lang, why: &str) -> String {
    crate::t!(S_THE_SWITCH_OF_SYSTEMS_CUT_OFF_LAST_TIME_COULDNT_BE_FINISHED, why = why)
}

/// Why the second system does not start yet while an update is in flight,
/// which the main system has to start once more to merge; `None` when none
/// is.
pub fn snapshot_system_note(_l: Lang, s: &SnapshotState) -> Option<&'static str> {
    let text = match s {
        SnapshotState::None => return None,
        SnapshotState::Snapshotted | SnapshotState::Merging => S_THE_SECOND_SYSTEM_DOESNT_START_UNTIL_THE_SYSTEM_UPDATE_MERGES,
        SnapshotState::MergeFailed => S_THE_SECOND_SYSTEM_DOESNT_START_UNTIL_THE_MAIN_SYSTEM_DEALS_WITH_THE_UPDATE,
        SnapshotState::Unknown => S_THE_SECOND_SYSTEM_DOESNT_START_UNTIL_THE_UPDATES_STATUS_CAN_BE_READ,
    };
    Some(text)
}

/// What an install script that writes to super does to an update in
/// flight; `None` when none is known to be.
pub fn snapshot_script_note(_l: Lang, s: &SnapshotState) -> Option<&'static str> {
    let text = match s {
        SnapshotState::None | SnapshotState::Unknown => return None,
        SnapshotState::Snapshotted | SnapshotState::Merging => S_A_SYSTEM_UPDATE_HASNT_FINISHED_MERGING_A_FLASHABLE_ZIP_THAT_REWRITES_PARTITIONS_IN_SUPER_KEEPS_IT_FROM_EVER_FINISHING,
        SnapshotState::MergeFailed => S_A_SYSTEM_UPDATE_FAILED_TO_MERGE_AND_THE_SYSTEM_HAS_TO_DEAL_WITH_IT_A_FLASHABLE_ZIP_THAT_REWRITES_PARTITIONS_IN_SUPER_KEEPS_IT_FROM_EVER_FINISHING,
    };
    Some(text)
}

/// Why the slot's partitions in super are not backed up while an update is
/// in flight; `None` when none is.
pub fn snapshot_backup_note(_l: Lang, s: &SnapshotState) -> Option<&'static str> {
    let text = match s {
        SnapshotState::None => return None,
        SnapshotState::Snapshotted | SnapshotState::Merging => {
            S_SYSTEM_PARTITIONS_ARENT_BACKED_UP_UNTIL_THE_UPDATE_MERGES
        }
        SnapshotState::MergeFailed => {
            S_SYSTEM_PARTITIONS_ARENT_BACKED_UP_UNTIL_THE_SYSTEM_DEALS_WITH_THE_UPDATE
        }
        SnapshotState::Unknown => {
            S_SYSTEM_PARTITIONS_ARENT_BACKED_UP_UNTIL_THE_UPDATES_STATUS_CAN_BE_READ
        }
    };
    Some(text)
}

/// Why backing up, or restoring, did not start.
pub fn backup_refusal(l: Lang, r: &BackupRefusal, restore: bool) -> String {
    Lang::speak(l);
    match r {
        BackupRefusal::Room { needed, free } => {
            let (needed, free) = (gb(*needed), gb(*free));
            crate::t!(S_NOT_ENOUGH_STORAGE_THE_BACKUP_NEEDS_AND_IS_FREE, needed = needed, free = free)
        }
        BackupRefusal::Update(state) => {
            let what = match restore {
                true => S_RESTORED,
                false => S_BACKED_UP,
            };
            let parts = if restore { "The boot and system partitions" } else { "System partitions" };
            match state {
                SnapshotState::Snapshotted | SnapshotState::Merging => crate::t!(S_ARENT_UNTIL_THE_UPDATE_MERGES_YOU_CAN_SEE_IT_IN_INSTALL, parts = parts, what = what),
                SnapshotState::MergeFailed => crate::t!(S_THE_UPDATE_FAILED_TO_MERGE_ARENT_UNTIL_THE_SYSTEM_DEALS_WITH_IT, parts = parts, what = what),
                SnapshotState::Unknown => crate::t!(S_ARENT_WHILE_THE_UPDATES_STATUS_CANT_BE_READ, parts = parts, what = what),
                SnapshotState::None => unreachable!("no update in flight holds anything back"),
            }
        }
        BackupRefusal::OtherPhone(device) => crate::t!(S_THIS_BACKUP_IS_FROM_ANOTHER_DEVICE_AND_CANT_BE_RESTORED_TO_THIS_PHONE, device = device),
        BackupRefusal::Resized(name) => crate::t!(S_ISNT_THE_SIZE_IT_WAS_AT_THE_BACKUP_SO_THE_SYSTEM_MAY_HAVE_BEEN_UPDATED_THE_BACKUPS_SYSTEM_PARTITIONS_CANT_BE_RESTORED_TO_THE_CURRENT_SYSTEM, name = name),
        BackupRefusal::OlderAndroid { was, now } => crate::t!(T_BACKUP_REFUSED_OLDER_ANDROID, was = was, now = now),
    }
}

/// What the install page says of the system update standing so, and the
/// line under it on what comes next; `next` is the slot the bootloader
/// starts next, where the boot control could tell.
pub fn update(_l: Lang, s: &Standing, next: Option<Slot>) -> (&'static str, Option<String>) {
    let line = |text: Text| Some(text.to_string());
    match s {
        Standing::None => (S_NO_UPDATE_WAITING_TO_MERGE, None),
        Standing::Unknown => (
            S_COULDNT_READ_THE_UPDATES_STATUS,
            line(S_COULDNT_READ_THE_UPDATES_RECORDS_IN_METADATA),
        ),
        Standing::Writing => (
            S_THE_UPDATE_ISNT_FULLY_WRITTEN,
            line(S_INSTALLING_GOES_ON_ONCE_THE_SYSTEM_STARTS),
        ),
        Standing::Installed(installed) => {
            let slot = installed.letter();
            let detail = match next {
                Some(next) if next == *installed => crate::t!(S_AFTER_A_REBOOT_THE_NEW_SYSTEM_STARTS_FROM_SLOT_AND_MERGES_ONCE_IT_HAS_STARTED, slot = slot),
                Some(_) => crate::t!(S_REBOOT_FROM_THE_SYSTEMS_SYSTEM_UPDATE_TO_START_SLOT_S_NEW_SYSTEM, slot = slot),
                None => crate::t!(S_MERGES_ONCE_SLOT_S_NEW_SYSTEM_STARTS, slot = slot),
            };
            (S_UPDATE_INSTALLED, Some(detail))
        }
        Standing::Waiting => (
            S_UPDATE_WAITING_TO_MERGE,
            line(S_MERGES_ONCE_THE_NEW_SYSTEM_STARTS_OR_CAN_BE_MERGED_HERE),
        ),
        Standing::Compressed => (
            S_UPDATE_WAITING_TO_MERGE,
            line(S_AN_UPDATE_OF_THIS_KIND_MERGES_IN_THE_SYSTEM_ONCE_IT_STARTS),
        ),
        Standing::Merging(_) => (S_MERGING_THE_UPDATE, None),
        Standing::Failed(code) => (
            S_THE_UPDATE_FAILED_TO_MERGE,
            Some(crate::t!(S_MERGING_GOES_ON_AFTER_A_REBOOT, code = format!("{code:?}"))),
        ),
        Standing::Merged => (
            S_UPDATE_MERGED,
            line(S_THE_FILES_THE_UPDATE_LEFT_ARE_CLEARED_WHEN_THE_SYSTEM_NEXT_STARTS),
        ),
    }
}

/// Where an update standing so is, beside the entry of its page.
/// A build's stamp (`2026-10-30T19:37:12Z`) as the page shows it: the day,
/// then the time to the minute; a build that was never stamped says so.
pub fn build_date(_l: Lang, stamp: &str) -> String {
    match stamp.get(..16) {
        Some(head) if stamp.len() == 20 && stamp.ends_with('Z') && stamp.as_bytes().get(10) == Some(&b'T') => {
            format!("{} {}", &head[..10], &head[11..16])
        }
        _ => S_UNKNOWN.to_string(),
    }
}

/// Why writing the downloaded image over this recovery failed.
pub fn install_failed(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_WRITE_IT, why = why)
}

pub fn data(_l: Lang, d: &Data) -> &'static str {
    match d {
        Data::Closed | Data::Opening | Data::Failed(_) => S_NOT_MOUNTED,
        Data::Locked { .. } => S_LOCKED,
        Data::Open => S_DECRYPTED,
        Data::Erased => S_WIPED,
    }
}

/// A part of the phone erasing goes through, as its page names it.
pub fn part(_l: Lang, p: Part) -> &'static str {
    match p {
        Part::Data => S_DATA_PARTITION,
        Part::Cache => S_CACHE_PARTITION,
        Part::Metadata => S_METADATA_PARTITION,
        Part::AppData => S_APP_DATA,
        Part::Media => S_INTERNAL_STORAGE,
        Part::AppCaches => S_APP_CACHES,
        Part::SystemCaches => S_SYSTEM_CACHES,
        Part::Art => S_ART_CACHE,
        Part::Logs => S_LOGS,
        Part::Updates => S_DOWNLOADED_UPDATES,
    }
}

/// A part of the phone erasing goes through, as an English sentence names
/// it.
fn part_in_sentence(p: Part) -> &'static str {
    match p {
        Part::Data => "the data partition",
        Part::Cache => "the cache partition",
        Part::Metadata => "the metadata partition",
        Part::AppData => "app data",
        Part::Media => "internal storage",
        Part::AppCaches => "app caches",
        Part::SystemCaches => "system caches",
        Part::Art => "the ART cache",
        Part::Logs => "the logs",
        Part::Updates => "the downloaded updates",
    }
}

/// A name that opens an English title, as it reads within a sentence: its
/// first letter small, unless the word is written all in capitals.
fn in_sentence(l: Lang, name: &str) -> String {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if first.is_uppercase() && !second.is_uppercase() => {
            l.lowercase(&name[..first.len_utf8()]) + &name[first.len_utf8()..]
        }
        _ => name.to_string(),
    }
}

/// Things named in a row: in Chinese with 、 between them, in English with
/// commas, each after the first as a sentence names it.
pub fn list<'a>(l: Lang, names: impl IntoIterator<Item = &'a str>) -> String {
    Lang::speak(l);
    let small = T_LIST_LOWERCASE_AFTER_FIRST[l as usize];
    let names: Vec<String> = names.into_iter().enumerate().map(|(k, n)| if small && k > 0 { in_sentence(l, n) } else { n.to_string() }).collect();
    names.join(&T_LIST_SEPARATOR)
}

/// Users by how the pages call them: the owner, then the others by number,
/// as「the owner, user 999」, or as an English sentence names them, as "the owner
/// and user 999".
pub fn users(l: Lang, users: &[u32]) -> String {
    Lang::speak(l);
    let names: Vec<String> = users
        .iter()
        .map(|&u| match u {
            0 => T_USERS_OWNER.to_string(),
            u => crate::t!(T_USERS_USER, u = u),
        })
        .collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => crate::t!(T_LIST_TWO, a = a, b = b),
        [rest @ .., last] => crate::t!(T_LIST_END, rest = rest.join(", "), last = last),
    }
}

/// Why erasing did not start or stopped short, and what the system said of
/// it when there is that.
pub fn erase_stop(l: Lang, s: &EraseStop) -> (String, Option<String>) {
    let said = |text: Text| text.to_string();
    match s {
        EraseStop::Update(Hold::Unconfirmed) => (
            said(S_THE_CURRENT_SLOTS_SYSTEM_UPDATE_HASNT_FINISHED_SO_NOTHING_CAN_BE_WIPED_YET_MERGE_IT_IN_INSTALL_THEN_TRY_AGAIN),
            None,
        ),
        EraseStop::Update(Hold::Merging) => (
            said(S_A_SYSTEM_UPDATE_IS_MERGING_SO_NOTHING_CAN_BE_WIPED_YET_YOU_CAN_SEE_IT_IN_INSTALL_TRY_AGAIN_ONCE_IT_HAS_MERGED),
            None,
        ),
        EraseStop::Update(Hold::MergeFailed) => (
            said(S_A_SYSTEM_UPDATE_FAILED_TO_MERGE_SO_NOTHING_CAN_BE_WIPED_YET_START_THE_SYSTEM_TO_DEAL_WITH_IT_THEN_TRY_AGAIN),
            None,
        ),
        EraseStop::NotRebuilt => (
            said(S_THIS_PHONES_SYSTEM_DOESNT_MAKE_AN_EMPTIED_DATA_PARTITION_ANEW_WHEN_IT_STARTS_SO_IT_CANT_BE_WIPED),
            None,
        ),
        EraseStop::NoCache => (said(S_THIS_PHONE_HAS_NO_CACHE_PARTITION), None),
        EraseStop::Erased => (
            said(S_THE_DATA_PARTITION_IS_EMPTY_AND_WILL_BE_MADE_ANEW_WHEN_THE_PHONE_NEXT_STARTS_THERES_NOTHING_TO_WIPE),
            None,
        ),
        EraseStop::Closed(why) => (
            said(S_COULDNT_OPEN_THE_DATA_PARTITION_SO_NOTHING_WAS_WIPED),
            Some(why.clone()),
        ),
        EraseStop::Locked(locked) => {
            let who = users(l, locked);
            let what = format!("The data of {who} isn't decrypted, so nothing was wiped. Enter the screen lock in Decrypt, then try again.");
            (what, None)
        }
        EraseStop::Failed(p, why) => {
            let what = format!("Couldn't wipe {}.", part_in_sentence(*p));
            (what, Some(why.clone()))
        }
    }
}

/// How work on whole partitions of a kind is told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verb {
    /// Under way: Repairing.
    going: &'static str,
    /// Done to a partition: repaired.
    done: &'static str,
    /// The work as a thing: Repair, as in Repair failed.
    noun: &'static str,
    /// The verb itself: repair, as in Couldn't repair vendor.
    base: &'static str,
}

impl Verb {
    pub fn of(kind: &PartKind) -> Verb {
        let (going, done, noun, base) = match kind {
            PartKind::Disable => ("Wiping", "wiped", "Wipe", "wipe"),
            PartKind::Unshare => ("Unsharing", "unshared", "Unsharing", "unshare"),
            PartKind::Repair => ("Repairing", "repaired", "Repair", "repair"),
            PartKind::Remake(_) => ("Formatting", "formatted", "Format", "format"),
        };
        Verb { going, done, noun, base }
    }

    /// Under way: Repairing.
    pub fn going(self, _l: Lang) -> String {
        crate::t!(S_TEXT, going = self.going)
    }

    /// Ended, with every partition done: Repair complete.
    pub fn complete(self, _l: Lang) -> String {
        crate::t!(S_COMPLETE, noun = self.noun)
    }

    /// Ended partway through the partitions: Wipe incomplete.
    pub fn incomplete(self, _l: Lang) -> String {
        crate::t!(S_INCOMPLETE, noun = self.noun)
    }

    /// Gone wrong: Repair failed.
    pub fn failed(self, _l: Lang) -> String {
        crate::t!(S_FAILED, noun = self.noun)
    }

    /// A partition the work ended before: Not repaired.
    pub fn not_done(self, _l: Lang) -> String {
        crate::t!(S_NOT, done = self.done)
    }

    /// What the page asks while the work goes on.
    pub fn hold_on(self, _l: Lang) -> String {
        S_DONT_POWER_OFF_UNTIL_ITS_DONE.to_string()
    }

    /// What could not be done to the partition `name`.
    pub fn failed_on(self, _l: Lang, name: &str) -> String {
        format!("Couldn't {} {name}", self.base)
    }
}

/// How a partition's work ended, as its row says it, `verb` telling of the
/// work: Repaired, Repair failed.
pub fn item_end(l: Lang, end: &ItemEnd, verb: Verb) -> String {
    let text = match end {
        ItemEnd::Erased => S_WIPED,
        ItemEnd::Unshared => S_UNSHARED,
        ItemEnd::NotShared(_) => S_NOTHING_TO_DO,
        ItemEnd::Clean => S_NO_ERRORS_FOUND,
        ItemEnd::Fixed => S_REPAIRED,
        ItemEnd::Made => S_FORMATTED,
        ItemEnd::Failed(_) => return verb.failed(l),
    };
    text.to_string()
}

/// Why work on whole partitions stopped before going through them, on a
/// phone whose codename is `codename`, and the details behind it when
/// there are any.
pub fn part_stop(l: Lang, stop: &PartStop, codename: &str) -> (String, Option<String>) {
    match stop {
        PartStop::Refused(r) => (erase_request_refusal(l, r, codename), None),
        PartStop::Unmounted(base) => (
            crate::t!(S_MOUNT_THE_PARTITION_IN_MOUNT_THEN_TRY_AGAIN, base = base),
            None,
        ),
        PartStop::Failed(why) => (UNEXPECTED.into(), Some(why.clone())),
    }
}

/// What the pages say of an error they have no words of their own for,
/// above what went wrong.
const UNEXPECTED: Text = S_SOMETHING_WENT_WRONG;

/// A file size, `7.1GB` or `96.0MB`.
pub fn bytes(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}GB", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1}MB", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.0}KB", n as f64 / 1e3),
        n => format!("{n}B"),
    }
}

/// The months, as English names them.
const MONTHS: [Text; 12] = [
    T_DATE_MONTH_JANUARY,
    T_DATE_MONTH_FEBRUARY,
    T_DATE_MONTH_MARCH,
    T_DATE_MONTH_APRIL,
    T_DATE_MONTH_MAY,
    T_DATE_MONTH_JUNE,
    T_DATE_MONTH_JULY,
    T_DATE_MONTH_AUGUST,
    T_DATE_MONTH_SEPTEMBER,
    T_DATE_MONTH_OCTOBER,
    T_DATE_MONTH_NOVEMBER,
    T_DATE_MONTH_DECEMBER,
];

/// A day of the calendar as the language writes it: `May 8, 2026`,
/// `May 8, 2026`.
fn day(l: Lang, year: i32, month: i32, d: i32) -> String {
    Lang::speak(l);
    let month = MONTHS[(month - 1) as usize];
    crate::t!(T_DATE_DAY, year = year, month = month, d = d)
}

/// `April 1, 2026`
pub fn patch(l: Lang, p: &PatchLevel) -> String {
    day(l, p.year.into(), p.month.into(), p.day.into())
}

/// The rules of each of [`TIME_ZONES`], read once from the ones the
/// recovery carries.
pub fn rules(zone: usize) -> &'static TimeZone {
    static RULES: OnceLock<Vec<TimeZone>> = OnceLock::new();
    let all = RULES.get_or_init(|| {
        TIME_ZONES.iter().map(|zone| TimeZone::get(zone.tz).expect("the recovery carries the rules of every zone listed")).collect()
    });
    &all[zone]
}

/// A Unix time as the calendar keeps it. A time past either end of the
/// calendar, as a damaged file's can be, is taken as that end.
fn instant(unix: i64) -> Timestamp {
    let unix = unix.clamp(Timestamp::MIN.as_second(), Timestamp::MAX.as_second());
    Timestamp::from_second(unix).expect("a time within the calendar")
}

/// A Unix time on the calendar and clock of `zone`.
fn local(unix: i64, zone: &TimeZone) -> DateTime {
    instant(unix).to_zoned(zone.clone()).datetime()
}

/// How far ahead of UTC the clocks of `zone` are at a Unix time, in
/// seconds: less than none to the west of it.
pub fn utc_offset_seconds(unix: i64, zone: &TimeZone) -> i32 {
    zone.to_offset(instant(unix)).seconds()
}

/// How far from UTC the clocks of `zone` are at a Unix time, as a list of
/// zones tells it: `UTC+08:00`, `UTC−03:30`.
pub fn utc_offset(unix: i64, zone: &TimeZone) -> String {
    let seconds = utc_offset_seconds(unix, zone);
    let minutes = seconds.unsigned_abs() / 60;
    format!("UTC{}{:02}:{:02}", if seconds < 0 { '−' } else { '+' }, minutes / 60, minutes % 60)
}

/// The day a Unix time falls on in `zone`, `2026年5月8日`.
pub fn date(l: Lang, unix: i64, zone: &TimeZone) -> String {
    Lang::speak(l);
    let d = local(unix, zone);
    day(l, d.year().into(), d.month().into(), d.day().into())
}

/// When a list entry last changed, as the stock file manager tells it
/// against `now`, when the folder was read: the time for today, month and
/// day for a file from this year, and the whole date for a folder from this
/// year or anything older; all in `zone`.
pub fn file_time(unix: i64, folder: bool, now: i64, zone: &TimeZone) -> String {
    let (day, today) = (local(unix, zone).date(), local(now, zone).date());
    if day == today {
        clock(unix, zone)
    } else if day.year() == today.year() && !folder {
        format!("{:02}/{:02}", day.month(), day.day())
    } else {
        format!("{}/{:02}/{:02}", day.year(), day.month(), day.day())
    }
}

/// A file's size as the stock file manager writes it: in steps of 1000,
/// going up a unit past 900, with at most two decimals and no trailing
/// zeros.
pub fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let (mut v, mut unit) = (bytes as f64, 0);
    while v > 900.0 && unit < UNITS.len() - 1 {
        v /= 1000.0;
        unit += 1;
    }
    let hundredths = (v * 100.0).round() as u64;
    let n = match hundredths {
        h if h % 100 == 0 => format!("{v:.0}"),
        h if h % 10 == 0 => format!("{v:.1}"),
        _ => format!("{v:.2}"),
    };
    format!("{n} {}", UNITS[unit])
}

/// A Unix time in `zone`, to the minute: `October 19, 2026, 02:31`,
/// `October 19, 2026, 02:31`.
pub fn datetime(l: Lang, unix: i64, zone: &TimeZone) -> String {
    Lang::speak(l);
    let (date, clock) = (date(l, unix, zone), clock(unix, zone));
    crate::t!(T_DATE_AT, date = date, clock = clock)
}

/// The time of day in `zone`, `HH:MM`, as the status bar shows it.
pub fn clock(unix: i64, zone: &TimeZone) -> String {
    let t = local(unix, zone);
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// A Unix time in `zone`, to the second, as the name of what is saved
/// then, which sorts by it: `20261021-133000`.
pub fn stamp(unix: i64, zone: &TimeZone) -> String {
    let t = local(unix, zone);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.year(), t.month(), t.day(), t.hour(), t.minute(), t.second())
}

/// A file's type and permissions as `ls -l` prints them: `drwxr-xr-x`.
pub fn mode(mode: u32) -> String {
    let kind = match mode & 0o170_000 {
        0o040_000 => 'd',
        0o120_000 => 'l',
        0o020_000 => 'c',
        0o060_000 => 'b',
        0o010_000 => 'p',
        0o140_000 => 's',
        _ => '-',
    };
    let mut out = String::from(kind);
    // The set-user, set-group and sticky bits show in each class's x.
    for (shift, special, set, unset) in [(6, 0o4000, 's', 'S'), (3, 0o2000, 's', 'S'), (0, 0o1000, 't', 'T')] {
        let bits = (mode >> shift) & 7;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        out.push(match (bits & 1 != 0, mode & special != 0) {
            (true, true) => set,
            (false, true) => unset,
            (true, false) => 'x',
            (false, false) => '-',
        });
    }
    out
}

/// The line under an entry's name in the file list, laid out as the stock
/// file manager lays it out, with dates told against `now`, when the folder
/// was read, in `zone`.
pub fn file_line(l: Lang, f: &FileRow, now: i64, zone: &TimeZone) -> String {
    Lang::speak(l);
    const DIVIDER: &str = "  |  ";
    match &f.kind {
        FileKind::Folder { items: Some(n) } => {
            let items = match (l, n) {
                (Lang::En, 1) => "1 item".to_string(),
                _ => crate::t!(S_ITEMS, n = n),
            };
            format!("{}{DIVIDER}{items}", file_time(f.modified, true, now, zone))
        }
        FileKind::Folder { items: None } => T_COMMON_UNREADABLE.to_string(),
        FileKind::File => format!("{}{DIVIDER}{}", file_time(f.modified, false, now, zone), file_size(f.size)),
        FileKind::Link { target, .. } => crate::t!(T_FILES_LINE_LINK_TO, target = target),
        FileKind::Special => {
            let what = match f.mode & 0o170_000 {
                0o020_000 => T_FILES_LINE_CHAR_DEVICE,
                0o060_000 => T_FILES_LINE_BLOCK_DEVICE,
                0o010_000 => T_FILES_LINE_PIPE,
                _ => T_FILES_LINE_SOCKET,
            };
            format!("{}{DIVIDER}{what}", file_time(f.modified, false, now, zone))
        }
    }
}

/// The parts a backup holds: `启动分区、系统分区`.
pub fn parts(l: Lang, held: &[bool; 5]) -> String {
    Lang::speak(l);
    list(l, BACKUP_PARTS.iter().zip(held).filter(|&(_, &on)| on).map(|(name, _)| &***name))
}

/// What an image is, and what it holds.
pub fn image_kind(l: Lang, kind: ImageKind) -> (&'static str, String) {
    Lang::speak(l);
    let (name, holds): (Text, String) = match kind {
        ImageKind::Boot { kernel: true, ramdisk: Ramdisk::Recovery } => (T_IMAGE_RECOVERY, T_IMAGE_HOLDS_KERNEL_AND_RECOVERY_RAMDISK.to_string()),
        ImageKind::Boot { kernel: false, ramdisk: Ramdisk::Recovery } => (T_IMAGE_RECOVERY, T_IMAGE_HOLDS_RECOVERY_RAMDISK.to_string()),
        ImageKind::Boot { kernel: true, ramdisk: Ramdisk::Generic } => (T_IMAGE_BOOT, T_IMAGE_HOLDS_KERNEL_AND_GENERIC_RAMDISK.to_string()),
        ImageKind::Boot { kernel: true, ramdisk: Ramdisk::None } => (T_IMAGE_BOOT, T_IMAGE_HOLDS_KERNEL.to_string()),
        ImageKind::Boot { kernel: false, .. } => (T_IMAGE_BOOT, T_IMAGE_HOLDS_GENERIC_RAMDISK.to_string()),
        ImageKind::VendorBoot => (T_IMAGE_VENDOR_BOOT, T_IMAGE_HOLDS_VENDOR_RAMDISK.to_string()),
        ImageKind::Dtbo => (T_IMAGE_DTBO, T_IMAGE_HOLDS_OVERLAYS.to_string()),
        ImageKind::Vbmeta => (T_IMAGE_VBMETA, T_IMAGE_HOLDS_VERIFIED_BOOT_DATA.to_string()),
        ImageKind::Super => (T_IMAGE_WHOLE_SUPER, T_IMAGE_HOLDS_LOGICAL_PARTITIONS.to_string()),
        ImageKind::Filesystem(filesystem) => (T_IMAGE_PARTITION, crate::t!(T_IMAGE_HOLDS_FILESYSTEM, fs = filesystem.name())),
        ImageKind::Other => (T_IMAGE_PARTITION, T_IMAGE_HOLDS_UNIDENTIFIED.to_string()),
    };
    (name, holds)
}

/// What a partition an image can go to is for.
pub fn partition_role(l: Lang, partition: &FlashTarget) -> &'static str {
    Lang::speak(l);
    match (partition.place, partition.name.as_str()) {
        (FlashPlace::Logical, _) => T_IMAGE_ROLE_LOGICAL,
        (FlashPlace::Single, _) => T_IMAGE_ROLE_WHOLE_SUPER,
        (FlashPlace::Slotted, "boot") => T_IMAGE_ROLE_BOOT,
        (FlashPlace::Slotted, "init_boot") => T_IMAGE_ROLE_INIT_BOOT,
        (FlashPlace::Slotted, "recovery") => T_IMAGE_ROLE_RECOVERY,
        (FlashPlace::Slotted, "vendor_boot") => T_IMAGE_ROLE_VENDOR_BOOT,
        (FlashPlace::Slotted, "dtbo") => T_IMAGE_ROLE_DTBO,
        (FlashPlace::Slotted, "vbmeta") => T_IMAGE_ROLE_VBMETA,
        (FlashPlace::Slotted, "vbmeta_system") => T_IMAGE_ROLE_VBMETA_SYSTEM,
        (FlashPlace::Slotted, "vbmeta_vendor") => T_IMAGE_ROLE_VBMETA_VENDOR,
        (FlashPlace::Slotted, _) => T_IMAGE_ROLE_PARTITION,
    }
}

/// `slot B`, `slots A and B`, `slot B`, `slots A and B`
pub fn slots(_l: Lang, slots: &[Slot]) -> String {
    if slots.is_empty() {
        return "the phone".into();
    }
    let letters: Vec<&str> = slots.iter().map(|s| s.letter()).collect();
    let joined = letters.join(S_AND);
    if slots.len() == 1 {
        format!("slot {joined}")
    } else {
        format!("slots {joined}")
    }
}

/// How long the screen stays on with nothing touched: `30 seconds`, `2 minutes`,
/// or `Never`.
pub fn screen_off(l: Lang, after_ms: Option<u64>) -> String {
    match after_ms {
        None => S_NEVER.into(),
        Some(ms) if ms < 60_000 => match (l, ms / 1000) {
            (Lang::En, 1) => "1 second".into(),
            (_, n) => crate::t!(S_SECONDS, n = n),
        },
        Some(ms) => match (l, ms / 60_000) {
            (Lang::En, 1) => "1 minute".into(),
            (_, n) => crate::t!(S_MINUTES, n = n),
        },
    }
}

/// A mount or unmount that failed, with why: `Couldn't mount vendor: …`
pub fn mount_failure(_l: Lang, m: &MountFailure) -> String {
    let (base, detail) = (&m.base, &m.detail);
    match m.mounting {
        true => crate::t!(S_COULDNT_MOUNT, base = base, detail = detail),
        false => crate::t!(S_COULDNT_UNMOUNT, base = base, detail = detail),
    }
}

/// Why a package that goes back to an older build or security patch is
/// offered anyway, in the zone at `zone` in [`TIME_ZONES`].
pub fn downgrade(l: Lang, d: &Downgrade, zone: &TimeZone) -> String {
    let mut said = Vec::new();
    if let Some((package, installed)) = d.build {
        let (package, installed) = (date(l, package, zone), date(l, installed, zone));
        said.push(crate::t!(S_THIS_PACKAGE_IS_OLDER_THAN_THE_CURRENT_SYSTEM_INSTALL_IT_ANYWAY, package = package, installed = installed));
    }
    if let Some((package, installed)) = &d.patch {
        said.push(crate::t!(S_THIS_PACKAGES_SECURITY_PATCH_IS_OLDER_THAN_THE_CURRENT_SYSTEMS_INSTALL_IT_ANYWAY, package = package, installed = installed));
    }
    said.join(" ")
}

/// Why a package from `source` was not installed, for a phone with this
/// codename, its dates in the zone at `zone` in [`TIME_ZONES`].
pub fn refusal(l: Lang, r: &Refusal, codename: &str, source: Source, zone: &TimeZone) -> String {
    Lang::speak(l);
    match r {
        Refusal::Unknown => match matches!(source, Source::Computer | Source::Rescue) {
            true => T_INSTALL_REFUSED_UNKNOWN_SEND.to_string(),
            false => T_INSTALL_REFUSED_UNKNOWN_CHOOSE.to_string(),
        },
        Refusal::Image => match matches!(source, Source::Computer | Source::Rescue) {
            true => T_INSTALL_REFUSED_IMAGE_SEND.to_string(),
            false => T_INSTALL_REFUSED_IMAGE_CHOOSE.to_string(),
        },
        Refusal::NotAb(kind) if kind.is_empty() => match matches!(source, Source::Computer | Source::Rescue) {
            true => T_INSTALL_REFUSED_UNTYPED_SEND.to_string(),
            false => T_INSTALL_REFUSED_UNTYPED_CHOOSE.to_string(),
        },
        Refusal::NotAb(kind) => match matches!(source, Source::Computer | Source::Rescue) {
            true => crate::t!(T_INSTALL_REFUSED_NOT_AB_SEND, kind = kind),
            false => crate::t!(T_INSTALL_REFUSED_NOT_AB_CHOOSE, kind = kind),
        },
        Refusal::NoSlots => S_AN_A_B_FULL_OTA_PACKAGE_CANT_BE_INSTALLED_ON_A_PHONE_WITHOUT_SLOTS.into(),
        Refusal::OtherDevice(devices) => crate::t!(T_INSTALL_REFUSED_OTHER_DEVICE, devices = devices, codename = codename),
        Refusal::OtherSerial => T_INSTALL_REFUSED_OTHER_SERIAL.to_string(),
        Refusal::Incremental => match matches!(source, Source::Computer | Source::Rescue) {
            true => T_INSTALL_REFUSED_INCREMENTAL_SEND.to_string(),
            false => T_INSTALL_REFUSED_INCREMENTAL_CHOOSE.to_string(),
        },
        Refusal::Older { package, installed } => {
            let (package, installed) = (date(l, *package, zone), date(l, *installed, zone));
            crate::t!(T_INSTALL_REFUSED_OLDER, package = package, installed = installed)
        }
        Refusal::OlderPatch { package, installed } => crate::t!(T_INSTALL_REFUSED_OLDER_PATCH, package = package, installed = installed),
        Refusal::NoPartition => T_INSTALL_REFUSED_NO_PARTITION.to_string(),
        Refusal::Battery { level, charging } => {
            let least = skyward_install::least_charge(*charging);
            crate::t!(T_INSTALL_REFUSED_BATTERY, level = level, least = least)
        }
        Refusal::Pending(state) => {
            let standing = snapshot(l, state);
            crate::t!(T_INSTALL_REFUSED_PENDING, standing = standing)
        }
        Refusal::OldHost => T_INSTALL_REFUSED_OLD_HOST.to_string(),
        Refusal::Unsigned => T_INSTALL_REFUSED_UNSIGNED.to_string(),
        Refusal::Unverified => T_INSTALL_REFUSED_UNVERIFIED.to_string(),
        Refusal::Panicked => T_INSTALL_REFUSED_PANICKED.to_string(),
        Refusal::SystemAsked => S_THE_SYSTEM_ASKED_FOR_ANOTHER_SYSTEM_TO_BE_INSTALLED_WHICH_ONLY_GOES_IN_BY_HAND_ON_THIS_PHONE
            .into(),
        Refusal::DataClosed => S_THE_OTHER_SYSTEM_GOES_INTO_THE_DATA_PARTITION_DECRYPT_IT_FIRST
            .into(),
        Refusal::SystemInstalled(name) => crate::t!(S_IS_INSTALLED_ALREADY_REMOVE_IT_IN_DUAL_BOOT_THEN_TRY_AGAIN, name = name),
        Refusal::NoRoom { least, room } => {
            let (least, room) = (bytes(*least), bytes(*room));
            crate::t!(S_THIS_SYSTEM_NEEDS_AT_LEAST_AND_THE_DATA_PARTITION_HAS_TO_SPARE, least = least, room = room)
        }
        Refusal::NotBrick(_) | Refusal::NoSerial => unreachable!("only a request to erase partitions is refused as {r:?}"),    }
}

/// Why the system's request to erase the partitions it lists was not
/// carried out, on a phone whose codename is `codename`.
pub fn erase_request_refusal(_l: Lang, r: &Refusal, codename: &str) -> String {
    match r {
        Refusal::Unsigned => S_THE_REQUEST_ISNT_SIGNED.into(),
        Refusal::Unverified => S_THE_REQUESTS_SIGNATURE_DIDNT_VERIFY.into(),
        Refusal::NotBrick(kind) if kind.is_empty() => S_THE_REQUEST_DOESNT_SAY_ITS_TYPE.into(),
        Refusal::NotBrick(kind) => crate::t!(S_THE_REQUESTS_TYPE_IS, kind = kind),
        Refusal::OtherDevice(devices) => {
            crate::t!(S_THE_REQUEST_IS_FOR_AND_THIS_PHONE_IS, devices = devices, codename = codename)
        }
        Refusal::OtherSerial => S_THE_REQUEST_IS_ONLY_FOR_DEVICES_WITH_CERTAIN_SERIAL_NUMBERS_AND_THIS_PHONE_ISNT_ONE_OF_THEM
            .into(),
        Refusal::NoSerial => S_THE_REQUEST_NAMES_NO_SERIAL_NUMBER.into(),
        other => unreachable!("a request to erase partitions is not refused as {other:?}"),
    }
}

/// What went wrong installing a package from `source`, and the details
/// behind it when there are any.
pub fn failure(l: Lang, f: &Failure, source: Source) -> (String, Option<String>) {
    Lang::speak(l);
    let said = |text: Text| text.to_string();
    match f {
        Failure::Engine(code) => {
            let what = match (Trouble::of(*code), source) {
                (Trouble::Signature, Source::Computer | Source::Rescue) => T_INSTALL_FAILED_SIGNATURE_SEND.to_string(),
                (Trouble::Signature, _) => T_INSTALL_FAILED_SIGNATURE_CHOOSE.to_string(),
                (Trouble::Damaged, _) => said(S_THE_PACKAGE_IS_DAMAGED_DOWNLOAD_IT_AGAIN),
                (Trouble::Older, _) => said(S_THE_PACKAGE_IS_TOO_OLD),
                (Trouble::NoSpace, _) => said(S_NOT_ENOUGH_SPACE_IN_THE_SUPER_PARTITION),
                (Trouble::Transfer, Source::Computer | Source::Rescue) => said(S_COULDNT_READ_THE_PACKAGE_CHECK_THE_CABLE_THEN_SEND_IT_AGAIN),
                (Trouble::Transfer, Source::File(Place::Storage) | Source::Opened { place: Place::Storage } | Source::Asked { .. }) => {
                    said(S_COULDNT_READ_THE_PACKAGE)
                }
                (Trouble::Transfer, Source::File(Place::UsbDrive) | Source::Opened { place: Place::UsbDrive }) => {
                    said(S_COULDNT_READ_THE_PACKAGE_CHECK_THE_USB_DRIVE_THEN_TRY_AGAIN)
                }
                (Trouble::Transfer, Source::File(Place::SdCard) | Source::Opened { place: Place::SdCard }) => {
                    said(S_COULDNT_READ_THE_PACKAGE_CHECK_THE_SD_CARD_THEN_TRY_AGAIN)
                }
                (Trouble::Write, _) => said(S_COULDNT_WRITE_A_PARTITION),
                (Trouble::Verify, _) => said(S_A_PARTITION_DIDNT_VERIFY),
                (Trouble::PostInstall, _) => said(S_COULDNT_FINISH_INSTALLING),
                (Trouble::Unsupported, _) => said(S_THIS_PACKAGES_FORMAT_ISNT_SUPPORTED),
                (Trouble::Other, _) => said(S_THE_UPDATER_RAN_INTO_AN_ERROR),
            };
            (what, Some(crate::t!(S_ERROR_CODE, code = code)))
        }
        Failure::Script(code) => {
            (crate::t!(S_THE_INSTALL_SCRIPT_FAILED_WITH_EXIT_CODE, code = code), None)
        }
        Failure::Disconnected => (
            said(S_THE_COMPUTER_STOPPED_SENDING_CHECK_THE_CABLE_THEN_SEND_IT_AGAIN),
            None,
        ),
        Failure::Unreadable(why) => match source {
            Source::File(Place::UsbDrive) | Source::Opened { place: Place::UsbDrive } => (
                said(S_COULDNT_READ_THE_FILE_CHECK_THE_USB_DRIVE_THEN_TRY_AGAIN),
                Some(why.clone()),
            ),
            Source::File(Place::SdCard) | Source::Opened { place: Place::SdCard } => (
                said(S_COULDNT_READ_THE_FILE_CHECK_THE_SD_CARD_THEN_TRY_AGAIN),
                Some(why.clone()),
            ),
            _ => (said(S_COULDNT_READ_THE_FILE), Some(why.clone())),
        },
        Failure::Changed => match source {
            Source::Computer | Source::Rescue => {
                (said(S_THE_FILE_CHANGED_WHILE_IT_WAS_SENT_SEND_IT_AGAIN), None)
            }
            Source::File(_) | Source::Opened { .. } | Source::Asked { .. } => {
                (said(S_THE_FILE_CHANGED_WHILE_IT_WAS_READ_CHOOSE_IT_AGAIN), None)
            }
        },
        Failure::Error(detail) => (said(UNEXPECTED), Some(detail.clone())),
    }
}

/// How many of a WLAN fan's three arcs a signal of `dbm` lights.
pub fn signal_level(dbm: i32) -> u8 {
    match dbm {
        d if d >= -60 => 3,
        d if d >= -70 => 2,
        d if d >= -80 => 1,
        _ => 0,
    }
}

/// How fast data goes, `bytes` a second, as the stock status bar writes it
/// over its unit: in KB/s up to 999 and in MB/s past that, to three
/// figures, two of them after the point below 10 and one below 100.
pub fn speed(bytes: u64) -> (String, &'static str) {
    let kb = bytes as f64 / 1024.0;
    let (v, unit) = if kb < 999.5 { (kb, "KB/s") } else { (kb / 1024.0, "MB/s") };
    let figures = if v < 9.995 {
        format!("{v:.2}")
    } else if v < 99.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    (figures, unit)
}

/// A signal's strength in words, as the stock network details say it.
pub fn signal(_l: Lang, dbm: i32) -> &'static str {
    match signal_level(dbm) {
        3 => S_EXCELLENT,
        2 => S_GOOD,
        1 => S_FAIR,
        _ => S_WEAK,
    }
}

/// The bands a network is on, as the tag after its name: none for 2.4 GHz
/// alone, as the stock WLAN page shows it.
pub fn band_tag(b: Bands) -> Option<String> {
    let names: Vec<&str> = [(b.ghz2, "2.4G"), (b.ghz5, "5G"), (b.ghz6, "6G")].into_iter().filter_map(|(on, n)| on.then_some(n)).collect();
    (names != ["2.4G"] && !names.is_empty()).then(|| names.join("/"))
}

/// The bands a network is on, in full.
pub fn bands(l: Lang, b: Bands) -> String {
    list(l, [(b.ghz2, "2.4 GHz"), (b.ghz5, "5 GHz"), (b.ghz6, "6 GHz")].into_iter().filter_map(|(on, n)| on.then_some(n)))
}

/// A generation of Wi-Fi, as the stock network details say it.
pub fn generation(_l: Lang, n: u8) -> String {
    crate::t!(S_WI_FI, n = n)
}

/// How a network is protected, as the system's network details name it.
pub fn security(_l: Lang, s: Security) -> &'static str {
    match s {
        Security::Open => S_NONE,
        Security::Owe => S_ENHANCED_OPEN,
        Security::Wep => "WEP",
        Security::Psk => "WPA3-Personal",
        Security::Sae => "WPA3-Personal",
        Security::PskSae => "WPA2/WPA3-Personal",
        Security::Enterprise => "WPA/WPA2-Enterprise",
    }
}

/// What the home page says beside its WLAN entry: the network joined, or
/// how the WLAN stands.
pub fn wlan_value(_l: Lang, w: &Wlan) -> &str {
    match (&w.power, &w.joined) {
        (Power::Off | Power::Failed(_), _) => S_OFF,
        (Power::Starting, _) => S_TURNING_ON,
        (Power::On, Some(Joined { stage: WlanStage::Connected(_), name, .. })) => name,
        (Power::On, Some(_)) => S_CONNECTING,
        (Power::On, None) => S_NOT_CONNECTED,
    }
}

/// How joining the network chosen goes, under its name; joined, how far it
/// reaches, as the system's WLAN page says it.
pub fn joining(_l: Lang, stage: &WlanStage) -> &'static str {
    match stage {
        WlanStage::Joining => S_CONNECTING,
        WlanStage::Addressing => S_GETTING_AN_IP_ADDRESS,
        WlanStage::Connected(link) => match link.reach {
            Some(Reach::Login(_)) => S_SIGN_IN_REQUIRED,
            Some(Reach::Offline(_)) => S_CONNECTED_NO_INTERNET,
            Some(Reach::Online) | None => S_CONNECTED,
        },
        WlanStage::WrongPassword => S_WRONG_PASSWORD,
        WlanStage::NotFound => S_NETWORK_NOT_FOUND,
        WlanStage::Failed => S_COULDNT_CONNECT,
        WlanStage::NoAddress(_) => S_COULDNT_GET_AN_IP_ADDRESS,
    }
}

/// What a network that wants a login in a browser first leaves to do,
/// with a recovery that has no browser to log in with.
const LOGIN: Text = S_NEEDS_A_SIGN_IN_IN_A_BROWSER_BEFORE_IT_REACHES_THE_INTERNET_AND_SKYWARD_HAS_NO_BROWSER_TO_SIGN_IN_WITH_USE_A_NETWORK_THAT_NEEDS_NO_SIGN_IN_INSTEAD_SUCH_AS_A_PHONES_HOTSPOT;

/// What the WLAN page says under the network joined of how far it reaches,
/// where it reaches short of the internet.
pub fn reach(_l: Lang, reach: &Reach) -> Option<String> {
    let login = LOGIN;
    match reach {
        Reach::Online => None,
        Reach::Login(_) => Some(crate::t!(S_THIS_NETWORK, login = login)),
        Reach::Offline(why) => Some(crate::t!(S_THIS_NETWORK_DOESNT_REACH_THE_INTERNET, why = why)),
    }
}

/// Why the update server gave no answer, as the update page says it.
pub fn unanswered(_l: Lang, why: &Unanswered) -> String {
    let login = LOGIN;
    match why {
        Unanswered::Login => crate::t!(S_COULDNT_CHECK_FOR_UPDATES_THE_WI_FI_NETWORK_JOINED, login = login),
        Unanswered::Offline(why) => crate::t!(S_COULDNT_CHECK_FOR_UPDATES_THE_WI_FI_NETWORK_JOINED_DOESNT_REACH_THE_INTERNET, why = why),
        Unanswered::Failed(why) => crate::t!(S_COULDNT_CHECK_FOR_UPDATES, why = why),
    }
}

/// A size the update server gives, such as 7.1G, with its unit spelled
/// out; one in another form shows as it came.
pub fn package_size(size: &str) -> String {
    match size.char_indices().last() {
        Some((at, unit @ ('K' | 'M' | 'G' | 'T'))) if size[..at].parse::<f64>().is_ok() => format!("{} {unit}B", &size[..at]),
        _ => size.to_string(),
    }
}

/// Why downloading the full package did not end with it whole.
pub fn download_failure(_l: Lang, f: &DownloadFailure) -> String {
    match f {
        DownloadFailure::NoRoom { needed, free } => {
            let (needed, free) = (file_size(*needed), file_size(*free));
            crate::t!(S_NOT_ENOUGH_INTERNAL_STORAGE_HAS_TO_BE_FREE_AND_IS, needed = needed, free = free)
        }
        DownloadFailure::Damaged => S_THE_IMAGE_DIDNT_VERIFY_AND_WAS_DELETED_DOWNLOAD_IT_AGAIN
            .into(),
        DownloadFailure::Changed => {
            S_THAT_RELEASE_HAS_BEEN_REPLACED_CHECK_FOR_UPDATES_AGAIN.into()
        }
        DownloadFailure::Other(why) => crate::t!(S_DOWNLOAD_FAILED, why = why),
    }
}

/// Why downloading Skyward's build did not end with it whole. It goes into
/// the recovery's own folder, which is in memory.
pub fn skyward_download_failure(l: Lang, f: &DownloadFailure) -> String {
    download_failure(l, f)
}

/// How the terminal page's shell ended.
pub fn term_end(l: Lang, end: &TermEnd) -> String {
    Lang::speak(l);
    match end {
        TermEnd::Exited(code) => crate::t!(S_THE_SHELL_EXITED_WITH_CODE, code = code),
        TermEnd::Signalled(signal) => crate::t!(S_SIGNAL_STOPPED_THE_SHELL, signal = signal),
        TermEnd::Other(status) => crate::t!(S_THE_SHELL_ENDED, status = status),
    }
}

/// What a computer is told internal storage is called, as the stock system
/// names it.
pub fn storage_name(_l: Lang) -> &'static str {
    S_INTERNAL_SHARED_STORAGE
}

/// File transfer kept internal storage from work that needed it back, as
/// the system says why.
pub fn transfer_kept(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_STOP_FILE_TRANSFER, why = why)
}

/// File transfer did not turn on, as the system says why.
pub fn transfer_failed(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_TURN_ON_FILE_TRANSFER, why = why)
}

/// File transfer did not turn off, as the system says why.
pub fn transfer_left_on(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_TURN_OFF_FILE_TRANSFER, why = why)
}

/// File transfer stopped on its own, as the system says why.
pub fn transfer_stopped(_l: Lang, why: &str) -> String {
    crate::t!(S_FILE_TRANSFER_STOPPED, why = why)
}

/// Merging the update failed, as the system says why.
pub fn merge_failed(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_MERGE_THE_UPDATE, why = why)
}

/// What work that takes a program of the installed system's `base`
/// partition asks while that partition is not mounted.
pub fn mount_first(_l: Lang, base: &str) -> String {
    crate::t!(S_MOUNT_THE_PARTITION_IN_MOUNT_FIRST, base = base)
}

/// The installed system's SELinux rules could not be read, as the system
/// says why.
pub fn rules_unread(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_READ_THE_SYSTEMS_SELINUX_RULES, why = why)
}

/// The logs were saved in `folder`.
pub fn exported(_l: Lang, folder: &str) -> String {
    crate::t!(S_EXPORTED_TO, folder = folder)
}

/// The logs were not saved, as the system says why.
pub fn export_failed(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_EXPORT, why = why)
}

/// A screenshot went into the gallery's screenshots.
pub const SCREENSHOT_SAVED: Text = S_SCREENSHOT_SAVED_TO_THE_GALLERY;

/// A screenshot is held until the owner's storage opens, and then goes into
/// the gallery's.
pub const SCREENSHOT_HELD: Text = S_SCREENSHOT_KEPT_IT_GOES_TO_THE_GALLERY_ONCE_DECRYPTED;

/// A screenshot was not saved, as the system says why.
pub fn screenshot_failed(_l: Lang, why: &str) -> String {
    crate::t!(S_COULDNT_SAVE_THE_SCREENSHOT, why = why)
}

/// The screenshots held while the owner's storage was closed did not go into
/// the gallery's, as the system says why.
pub fn screenshots_not_kept(_l: Lang, why: &str) -> String {
    crate::t!(S_KEPT_SCREENSHOTS_COULDNT_GO_TO_THE_GALLERY, why = why)
}

/// The name a screenshot taken `unix_ms` milliseconds into Unix time is saved
/// under, in `zone`: as the system names its own, the time to the
/// millisecond and then where it was taken,
/// `Screenshot_2026-10-26-01-45-00-123_Skyward.png`.
pub fn screenshot_name(unix_ms: i64, zone: &TimeZone) -> String {
    let t = local(unix_ms.div_euclid(1000), zone);
    format!(
        "Screenshot_{:04}-{:02}-{:02}-{:02}-{:02}-{:02}-{:03}_Skyward.png",
        t.year(),
        t.month(),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        unix_ms.rem_euclid(1000)
    )
}

/// What the terminal is told while a command it runs holds it.
pub const TERMINAL_BUSY: Text = S_THE_TERMINAL_IS_RUNNING_A_COMMAND_END_IT_THEN_TRY_AGAIN;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::listed;

    const HANS: Lang = Lang::Hans;

    // Xiaomi 13 Ultra (ishtar, 16 GB + 512 GB): readings from `skyward info`
    // and the strings its stock About pages print for them.
    // Xiaomi 17 Ultra (nezha, 16 GB + 1 TB): MemTotal from its boot log and
    // the userdata size from `fastboot getvar all`.
    #[test]
    fn ram_rounds_to_module_size() {
        assert_eq!(ram(15_556_972), "16.0 GB");
        assert_eq!(ram(15_472_464), "16.0 GB");
    }

    #[test]
    fn storage_matches_the_stock_settings() {
        let ishtar = Storage { total: 496_550_785_024, free: Some(61_300_000_000) };
        assert_eq!(capacity(ishtar.total), "512GB");
        assert_eq!(storage_used(&ishtar).unwrap(), "450.7GB/512GB");
        assert_eq!(capacity(0xF2_091F_B000), "1TB");
        assert_eq!(storage_used(&Storage { total: 1, free: None }), None);
    }

    #[test]
    fn cpu_summary() {
        let nezha = Cpu { cores: 8, max_khz: Some(4_608_000) };
        assert_eq!(cpu(HANS, &Cpu { cores: 8, max_khz: Some(3_187_200) }), "Octa-core, up to 3.19GHz");
        assert_eq!(cpu(HANS, &nezha), "Octa-core, up to 4.61GHz");
        assert_eq!(cpu(HANS, &Cpu { cores: 2, max_khz: None }), "Dual-core");
        assert_eq!(cpu(Lang::En, &Cpu { cores: 12, max_khz: None }), "12-core");
    }

    // Xiaomi 13 Ultra battery as `skyward info` read it.
    #[test]
    fn battery_lines() {
        let b = Battery {
            level: 100,
            charge: Charge::Full,
            temp: Some(338),
            health: Some("Good".into()),
            cycles: Some(169),
            design: Some(5_500_000),
            full: Some(5_095_000),
            voltage: Some(4_482_000),
            quick: false,
            plugged: true,
        };
        assert_eq!(level(HANS, &b), "100% · Full");
        assert_eq!(celsius(b.temp.unwrap()), "33.8°C");
        assert_eq!([degrees(352), degrees(400), degrees(-5)], ["35.2", "40.0", "-0.5"], "to the tenth, a whole degree too");
        assert_eq!(wear(HANS, &b).unwrap(), "Good · Maximum capacity 93%");
        assert_eq!(mah(b.design.unwrap()), "5500mAh");
        assert_eq!(volts(b.voltage.unwrap()), "4.48V");
    }

    // Xiaomi 17 Ultra build and panel, as its stock settings print them.

    #[test]
    fn sizes_and_dates() {
        assert_eq!(bytes(7_103_041_280), "7.1GB");
        assert_eq!(bytes(100_663_296), "100.7MB");
        assert_eq!(bytes(131_072), "131KB");
        assert_eq!(bytes(64), "64B");
        // The Xiaomi 13 Ultra's installed system, by its ro.build.date.utc.
        assert_eq!(date(HANS, 1_778_243_655, china()), "2026年5月8日");
        assert_eq!(date(Lang::En, 1_778_243_655, china()), "May 8, 2026");
        assert_eq!(date(HANS, 0, china()), "1970年1月1日");
        // Midnight on a leap day in UTC is eight in the morning in China.
        assert_eq!(date(HANS, 1_709_164_800, china()), "2024年2月29日");
        assert_eq!(date(HANS, 1_709_164_800 - 8 * 3600 - 1, china()), "2024年2月28日");
        assert_eq!(patch(HANS, &PatchLevel { year: 2026, month: 4, day: 1 }), "2026年4月1日");
    }

    #[test]
    fn times_to_the_minute_in_china() {
        // 2026-10-18 18:31 UTC is 02:31 the next morning in Beijing.
        assert_eq!(datetime(HANS, 1_792_348_260, china()), "2026年10月19日 02:31");
        assert_eq!(datetime(Lang::En, 1_792_348_260, china()), "October 19, 2026, 02:31");
        assert_eq!(clock(1_792_348_260, china()), "02:31");
        // Midnight in Beijing is 16:00 UTC the day before.
        assert_eq!(clock(1_792_339_200, china()), "00:00");
        assert_eq!(stamp(1_792_348_265, china()), "20261019-023105");
    }
    #[test]
    fn a_screenshot_is_named_as_the_system_names_its_own() {
        assert_eq!(screenshot_name(1_792_348_265_007, china()), "Screenshot_2026-10-19-02-31-05-007_Skyward.png");
        assert_eq!(screenshot_name(1_792_348_265_999, zone("UTC")), "Screenshot_2026-10-18-18-31-05-999_Skyward.png", "in the zone chosen");
    }

    /// The rules of a zone listed, by its name in the tz database.
    fn zone(name: &str) -> &'static TimeZone {
        rules(listed(name).expect("a zone listed"))
    }

    /// China's, which most of the tests tell their times in.
    fn china() -> &'static TimeZone {
        zone("Asia/Shanghai")
    }

    #[test]
    fn a_list_of_zones_tells_how_far_each_is_from_utc() {
        // 2026-07-01 12:00 UTC, and 2026-01-15 12:00 UTC.
        let (summer, winter) = (1_782_907_200, 1_768_478_400);
        assert_eq!(utc_offset(summer, china()), "UTC+08:00");
        assert_eq!(utc_offset(summer, zone("UTC")), "UTC+00:00");
        assert_eq!((utc_offset(summer, zone("Europe/London")), utc_offset(winter, zone("Europe/London"))), ("UTC+01:00".into(), "UTC+00:00".into()));
        assert_eq!((utc_offset(summer, zone("America/New_York")), utc_offset(winter, zone("America/New_York"))), ("UTC−04:00".into(), "UTC−05:00".into()));
        assert_eq!(utc_offset(summer, zone("Asia/Kolkata")), "UTC+05:30");
        assert_eq!(utc_offset(summer, zone("Asia/Kathmandu")), "UTC+05:45");
        assert_eq!((utc_offset(summer, zone("Australia/Adelaide")), utc_offset(winter, zone("Australia/Adelaide"))), ("UTC+09:30".into(), "UTC+10:30".into()));
        assert_eq!(utc_offset_seconds(winter, zone("America/Los_Angeles")), -8 * 3600);
    }

    #[test]
    fn the_recovery_carries_the_rules_of_every_name_a_zone_is_known_by() {
        let mut names: Vec<&str> = TIME_ZONES.iter().flat_map(|zone| std::iter::once(zone.tz).chain(zone.also.iter().copied())).collect();
        for name in &names {
            assert!(TimeZone::get(name).is_ok(), "{name}");
        }
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all, "each name is one zone's");
    }

    #[test]
    fn the_places_that_share_a_zone_s_name_keep_its_time() {
        // Each month's middle, from 2026-01-15 12:00 UTC on.
        let months: Vec<i64> = (0..24).map(|k| 1_768_478_400 + k * 2_629_800).collect();
        let mut apart = Vec::new();
        for zone in &TIME_ZONES {
            let own = TimeZone::get(zone.tz).unwrap();
            for also in zone.also {
                let other = TimeZone::get(also).unwrap();
                if months.iter().any(|&at| utc_offset_seconds(at, &other) != utc_offset_seconds(at, &own)) {
                    apart.push((zone.tz, *also));
                }
            }
        }
        assert_eq!(apart, [], "names whose clocks part from their zone's");
    }


    #[test]
    fn a_time_past_the_calendar_shows_as_its_end() {
        assert_eq!(date(HANS, i64::MAX, china()), "9999年12月31日");
        assert_eq!(date(HANS, i64::MIN, zone("UTC")), "-9999年1月2日");
        assert_eq!(date(Lang::En, i64::MAX, china()), "December 31, 9999");
    }
    #[test]
    fn modes_read_as_ls_prints_them() {
        assert_eq!(mode(0o040_755), "drwxr-xr-x");
        assert_eq!(mode(0o100_644), "-rw-r--r--");
        assert_eq!(mode(0o120_777), "lrwxrwxrwx");
        assert_eq!(mode(0o041_777), "drwxrwxrwt", "the sticky /tmp");
        assert_eq!(mode(0o104_755), "-rwsr-xr-x", "set-user on an executable");
        assert_eq!(mode(0o020_600), "crw-------");
    }

    #[test]
    fn entries_say_what_they_are() {
        // Changed at 2026-10-19 02:31 in Beijing; listed a week later.
        let row = |kind, size, mode| FileRow { name: "x".into(), kind, size, modified: 1_792_348_260, mode, uid: 0, gid: 0 };
        let later = 1_792_348_260 + 7 * 86_400;
        assert_eq!(file_line(HANS, &row(FileKind::Folder { items: Some(6) }, 4096, 0o040_755), later, china()), "2026/10/19  |  6 项");
        assert_eq!(file_line(Lang::Hant, &row(FileKind::Folder { items: Some(6) }, 4096, 0o040_755), later, china()), "2026/10/19  |  6 項");
        assert_eq!(file_line(Lang::En, &row(FileKind::Folder { items: Some(6) }, 4096, 0o040_755), later, china()), "2026/10/19  |  6 items");
        assert_eq!(file_line(Lang::En, &row(FileKind::Folder { items: Some(1) }, 4096, 0o040_755), later, china()), "2026/10/19  |  1 item");
        assert_eq!(file_line(HANS, &row(FileKind::Folder { items: None }, 4096, 0o040_700), later, china()), "无法读取");
        assert_eq!(file_line(HANS, &row(FileKind::File, 26_950, 0o100_644), later, china()), "10/19  |  26.95 KB");
        let link = FileKind::Link { target: "/storage/self/primary".into(), folder: true };
        assert_eq!(file_line(HANS, &row(link, 21, 0o120_777), later, china()), "链接到 /storage/self/primary");
        assert_eq!(file_line(HANS, &row(FileKind::Special, 0, 0o060_600), later, china()), "10/19  |  块设备");
        assert_eq!(file_line(Lang::En, &row(FileKind::Special, 0, 0o060_600), later, china()), "10/19  |  Block device");
    }
    #[test]
    fn list_dates_are_told_against_the_day_the_folder_was_read() {
        // 2026-10-19 02:31 in Beijing.
        let at = 1_792_348_260;
        assert_eq!(file_time(at, false, at + 3600, china()), "02:31", "today: the time");
        assert_eq!(file_time(at, true, at + 3600, china()), "02:31", "a folder today too");
        assert_eq!(file_time(at, false, at + 86_400, china()), "10/19", "this year: a file's month and day");
        assert_eq!(file_time(at, true, at + 86_400, china()), "2026/10/19", "this year: a folder's whole date");
        assert_eq!(file_time(at, false, at + 90 * 86_400, china()), "2026/10/19", "another year: the whole date");
        // 2026-10-18 23:59 UTC is already the 19th in Beijing.
        assert_eq!(file_time(1_792_367_940, false, at, china()), "07:59");
        // In London the file changed on the evening of the 18th, the day
        // before.
        assert_eq!(file_time(1_792_348_260, false, 1_792_367_940, zone("Europe/London")), "10/18");
    }

    #[test]
    fn sizes_go_up_a_unit_past_900_with_two_decimals_at_most() {
        assert_eq!(file_size(0), "0 B");
        assert_eq!(file_size(900), "900 B");
        assert_eq!(file_size(901), "0.9 KB");
        assert_eq!(file_size(42_633), "42.63 KB");
        assert_eq!(file_size(26_950), "26.95 KB");
        assert_eq!(file_size(1_090_000), "1.09 MB");
        assert_eq!(file_size(634_960), "634.96 KB");
        assert_eq!(file_size(2_000_000_000), "2 GB");
        assert_eq!(file_size(1_500_000), "1.5 MB");
    }

    #[test]
    fn a_backup_lists_its_parts() {
        assert_eq!(parts(HANS, &[true, true, false, false, true]), "启动分区、系统分区、基带与 EFS");
        assert_eq!(parts(Lang::Hant, &[true, true, false, true, true]), "啟動分割區、系統分割區、內部儲存空間、基頻與 EFS");
        assert_eq!(
            parts(Lang::En, &[true, true, true, true, true]),
            "Boot partitions, system partitions, data partition, internal storage, modem and EFS"
        );
    }

    #[test]
    fn a_data_partition_of_a_newer_android_is_said_not_to_go_back() {
        let older = BackupRefusal::OlderAndroid { was: "17".into(), now: "16".into() };
        assert_eq!(
            backup_refusal(HANS, &older, true),
            "该备份的 data 分区来自 Android 17，本机当前为 Android 16，无法恢复到更低的 Android 版本。"
        );
        assert_eq!(
            backup_refusal(Lang::En, &older, true),
            "This backup's data partition is from Android 17, and this phone runs Android 16. An older Android can't read it, so it can't be restored."
        );
    }


    #[test]
    fn reasons_read_as_sentences() {
        let pc = Source::Computer;
        assert_eq!(refusal(HANS, &Refusal::OtherDevice("nezha".into()), "ishtar", pc, china()), "该更新包适用于 nezha，本机为 ishtar。");
        assert_eq!(
            refusal(HANS, &Refusal::Older { package: 1_770_000_000, installed: 1_778_243_655 }, "ishtar", pc, china()),
            "该更新包的构建日期为 2026年2月2日，早于当前系统的 2026年5月8日。"
        );
        assert_eq!(
            refusal(Lang::En, &Refusal::Older { package: 1_770_000_000, installed: 1_778_243_655 }, "ishtar", pc, china()),
            "This package was built on February 2, 2026, before the current system, built on May 8, 2026."
        );
        assert_eq!(refusal(HANS, &Refusal::Battery { level: 12, charging: true }, "ishtar", pc, china()), "电量仅剩 12%，请充电至 15% 以上后重试。");
        assert_eq!(
            refusal(HANS, &Refusal::Pending(SnapshotState::Snapshotted), "ishtar", pc, china()),
            "更新已写入，等待合并。请重启到系统，完成上一次更新后重试。"
        );
        assert_eq!(
            refusal(Lang::En, &Refusal::Pending(SnapshotState::Snapshotted), "ishtar", pc, china()),
            "Update written, waiting to merge. Reboot to the system to finish the last update, then try again."
        );
        assert_eq!(failure(HANS, &Failure::Engine(26), pc), ("更新包签名验证失败，请发送官方更新包。".into(), Some("错误代码：26".into())));
        assert_eq!(failure(Lang::Hant, &Failure::Engine(26), pc), ("更新檔簽章驗證失敗，請傳送官方更新檔。".into(), Some("錯誤代碼：26".into())));
        assert_eq!(failure(HANS, &Failure::Error("open ep0: busy".into()), pc).1.as_deref(), Some("open ep0: busy"));
        assert_eq!(failure(HANS, &Failure::Script(1), pc), ("安装脚本运行失败，退出码为 1。".into(), None));
        assert_eq!(refusal(HANS, &Refusal::Unsigned, "ishtar", pc, china()), "该刷机包未签名，请关闭「验证刷机包签名」后重试。");
        assert_eq!(refusal(HANS, &Refusal::Unverified, "ishtar", pc, china()), "该刷机包未通过签名验证，请关闭「验证刷机包签名」后重试。");
    }

    #[test]
    fn a_file_chosen_is_answered_with_choosing_another() {
        let file = Source::File(Place::Storage);
        assert_eq!(refusal(HANS, &Refusal::Unknown, "ishtar", file, china()), "无法识别该文件，请选择 A/B 完整更新包、刷机包或分区镜像。");
        assert_eq!(
            refusal(Lang::En, &Refusal::Unknown, "ishtar", file, china()),
            "This file isn't recognized. Choose an A/B full OTA package, a flashable zip or a partition image."
        );
        assert_eq!(refusal(HANS, &Refusal::Incremental, "ishtar", file, china()), "无法安装增量更新包，请选择完整更新包。");
        assert_eq!(failure(HANS, &Failure::Engine(26), file).0, "更新包签名验证失败，请选择官方更新包。");
        assert_eq!(failure(HANS, &Failure::Changed, file).0, "文件在读取过程中被修改，请重新选择。");
        let gone = "read /sdcard/Download/ota.zip: Input/output error (os error 5)";
        assert_eq!(failure(HANS, &Failure::Unreadable(gone.into()), file), ("读取文件失败。".into(), Some(gone.into())));
        let pulled = failure(HANS, &Failure::Unreadable(gone.into()), Source::File(Place::UsbDrive));
        assert_eq!(pulled.0, "读取文件失败，请检查 U 盘连接后重试。", "a drive that came out is checked first");
    }



    #[test]
    fn a_speed_is_written_to_three_figures_over_its_unit() {
        let s = |bytes| {
            let (figures, unit) = speed(bytes);
            format!("{figures} {unit}")
        };
        // As the 17 Ultra's status bar showed slow ones.
        assert_eq!(s(0), "0.00 KB/s");
        assert_eq!(s(61), "0.06 KB/s");
        assert_eq!(s(7188), "7.02 KB/s");
        assert_eq!(s(12_800), "12.5 KB/s");
        assert_eq!(s(512_000), "500 KB/s");
        assert_eq!(s(1_023_000), "999 KB/s");
        assert_eq!(s(1_024_000), "0.98 MB/s", "past 999 KB/s the unit grows");
        assert_eq!(s(42_772_090), "40.8 MB/s");
    }


    #[test]
    fn a_shell_tells_how_it_ended() {
        assert_eq!(term_end(HANS, &TermEnd::Exited(0)), "shell 已退出，退出码 0");
        assert_eq!(term_end(Lang::Hant, &TermEnd::Signalled(9)), "shell 已被訊號 9 終止");
        assert_eq!(term_end(Lang::En, &TermEnd::Exited(127)), "The shell exited with code 127");
    }

    #[test]
    fn every_language_writes_a_date_in_its_own_order_with_its_own_month() {
        // The Xiaomi 13 Ultra's installed system, by its ro.build.date.utc.
        let built = 1_778_243_655;
        assert_eq!(date(Lang::Hant, built, china()), "2026年5月8日");
        assert_eq!(date(Lang::Tr, built, china()), "8 Mayıs 2026");
        assert_eq!(date(Lang::Ru, built, china()), "8 мая 2026 г.");
        assert_eq!(date(Lang::De, built, china()), "8. Mai 2026");
        assert_eq!(date(Lang::Fr, built, china()), "8 mai 2026");
        assert_eq!(date(Lang::Pl, built, china()), "8 maja 2026");
        assert_eq!(date(Lang::Ja, built, china()), "2026年5月8日");
        for l in Lang::ALL {
            let written = date(l, built, china());
            assert!(written.contains("2026") && written.contains('8'), "{l:?} writes the year and the day: {written}");
            let timed = datetime(l, built, china());
            assert!(timed.contains(&written) && timed.contains(&clock(built, china())), "{l:?} writes the time with the date: {timed}");
        }
    }


    #[test]
    fn a_row_of_names_is_set_and_ended_as_its_language_does() {
        assert_eq!(list(Lang::De, ["ART-Cache", "App-Daten"]), "ART-Cache, App-Daten", "German keeps its nouns' capitals");
        assert_eq!(list(Lang::Ru, ["Кэш ART", "Данные приложений"]), "Кэш ART, данные приложений");
        assert_eq!(list(Lang::Tr, ["ART önbelleği", "İndirilenler", "Isı kayıtları"]), "ART önbelleği, indirilenler, ısı kayıtları", "by Turkish's own small letters");
        assert_eq!(list(Lang::Ja, ["ART キャッシュ", "アプリのデータ"]), "ART キャッシュ、アプリのデータ");
        assert_eq!(users(Lang::Tr, &[0, 10]), "cihaz sahibi ve kullanıcı 10");
        assert_eq!(users(Lang::Ru, &[0, 10, 999]), "владелец, пользователь 10 и пользователь 999");
        assert_eq!(users(Lang::Fr, &[10]), "l’utilisateur 10");
    }}
