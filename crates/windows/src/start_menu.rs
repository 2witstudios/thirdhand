//! The apps in the Start menu.

use std::sync::OnceLock;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN_NORMALDISPLAY,
};
use windows::core::{GUID, Interface, PWSTR, Result};

pub(crate) struct Entry {
    pub(crate) name: String,
    /// Its name in the system.
    pub(crate) id: String,
    /// The program it starts, and with what. Empty for Store apps.
    pub(crate) target: String,
    pub(crate) args: String,
    /// Where a Store app is.
    pub(crate) folder: String,
}

/// Read once: it takes a moment, and an app installed since is found by its path.
pub(crate) fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| read().unwrap_or_default())
}

const fn key(set: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(set), pid }
}
const TARGET: PROPERTYKEY = key(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25, 2);
const ARGUMENTS: PROPERTYKEY = key(0x436F2667_14E2_4FEB_B30A_146C53B5B674, 100);
const FOLDER: PROPERTYKEY = key(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3, 15);

fn taken(text: PWSTR) -> String {
    // SAFETY: the system made this text for us, and it is freed once, after it was copied.
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        copy
    }
}

fn read() -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    // SAFETY: ordinary calls on interfaces that live until the end of the block.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let each: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            if each.Next(&mut one, None).is_err() {
                break;
            }
            let Some(item) = one[0].take() else { break };
            let item: IShellItem2 = item.cast()?;
            let text = |k: &PROPERTYKEY| item.GetString(k).map(taken).unwrap_or_default();
            out.push(Entry {
                name: taken(item.GetDisplayName(SIGDN_NORMALDISPLAY)?),
                id: text(&PKEY_AppUserModel_ID),
                target: text(&TARGET),
                args: text(&ARGUMENTS),
                folder: text(&FOLDER),
            });
        }
    }
    Ok(out)
}
