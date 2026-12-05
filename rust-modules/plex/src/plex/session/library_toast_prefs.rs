//! **The "new in your library" toast's settings** (Settings > System > New in your library): whether
//! it shows, how a run of new items is grouped, which shape it takes, and the corner of each state.
//! One value, one key (`library_toast`), per profile like [`super::UnderPosters`]; only the server
//! owner's profile reads it (`plx_data::stores::library_toast`), so another profile's record is inert.
//! Each field is soft-parsed on its own: an unknown spelling costs that field, never the record.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// How a run of new items becomes toasts. Absence is `Default`.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastGrouping {
    /// One toast per batch while browsing; during one playback, one per show (a show already
    /// announced in that playback stays quiet until it ends).
    #[default]
    #[serde(rename = "default")]
    Default,
    /// At most one toast every 30 minutes, holding everything since the last.
    #[serde(rename = "every_30_min")]
    Every30Min,
    /// Every batch, after the cool-down.
    #[serde(rename = "all")]
    All,
}

/// Which shape the toast takes in each state. Absence is `Default`.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastSize {
    /// The card while browsing, the pill while watching.
    #[default]
    #[serde(rename = "default")]
    Default,
    /// The card in both states.
    #[serde(rename = "card")]
    Card,
    /// The pill in both states.
    #[serde(rename = "pill")]
    Pill,
}

/// A corner of the safe area.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastCorner {
    #[serde(rename = "top_left")]
    TopLeft,
    #[default]
    #[serde(rename = "top_right")]
    TopRight,
    #[serde(rename = "bottom_left")]
    BottomLeft,
    #[serde(rename = "bottom_right")]
    BottomRight,
}

macro_rules! laddered {
    ($ty:ty, [$($v:expr),* $(,)?]) => {
        impl $ty {
            /// Every option, the order the picker lists them in.
            pub const LADDER: &'static [$ty] = &[$($v),*];

            /// An in-memory index back to an option; out of range is the default.
            pub fn from_index(i: u8) -> $ty {
                Self::LADDER.get(i as usize).copied().unwrap_or_default()
            }

            pub fn index(self) -> u8 {
                Self::LADDER.iter().position(|&m| m == self).unwrap_or(0) as u8
            }
        }
    };
}
laddered!(ToastGrouping, [ToastGrouping::Default, ToastGrouping::Every30Min, ToastGrouping::All]);
laddered!(ToastSize, [ToastSize::Default, ToastSize::Card, ToastSize::Pill]);
laddered!(ToastCorner, [ToastCorner::TopLeft, ToastCorner::TopRight, ToastCorner::BottomLeft, ToastCorner::BottomRight]);

/// The toast's settings. Absence is [`LibraryToastPrefs::DEFAULT`]: on, Default grouping, Default
/// size, the card top right and the pill bottom right (the approved mock-ups).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibraryToastPrefs {
    #[serde(default = "on", deserialize_with = "de_soft_on")]
    pub on: bool,
    #[serde(default, deserialize_with = "de_soft_field")]
    pub grouping: ToastGrouping,
    #[serde(default, deserialize_with = "de_soft_field")]
    pub size: ToastSize,
    #[serde(default, deserialize_with = "de_soft_field")]
    pub card_corner: ToastCorner,
    #[serde(default = "pill_corner", deserialize_with = "de_soft_pill_corner")]
    pub pill_corner: ToastCorner,
}

fn on() -> bool {
    true
}

fn pill_corner() -> ToastCorner {
    ToastCorner::BottomRight
}

fn de_soft_on<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(Value::deserialize(d).ok().and_then(|v| v.as_bool()).unwrap_or(true))
}

fn de_soft_field<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(Value::deserialize(d).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())
}

fn de_soft_pill_corner<'de, D: Deserializer<'de>>(d: D) -> Result<ToastCorner, D::Error> {
    Ok(Value::deserialize(d).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or(ToastCorner::BottomRight))
}

impl Default for LibraryToastPrefs {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl LibraryToastPrefs {
    pub const DEFAULT: LibraryToastPrefs = LibraryToastPrefs {
        on: true,
        grouping: ToastGrouping::Default,
        size: ToastSize::Default,
        card_corner: ToastCorner::TopRight,
        pill_corner: ToastCorner::BottomRight,
    };

    /// Nine bits for the live cell: "off" in bit 0, grouping in bits 1-2, size in bits 3-4, the
    /// card's corner in bits 5-6 and the pill's in bits 7-8. "Off" rather than "on" so the default
    /// is not all zero bits only by accident of order; [`Self::DEFAULT`]'s packing is the seed.
    pub fn pack(self) -> u16 {
        u16::from(!self.on)
            | (u16::from(self.grouping.index()) << 1)
            | (u16::from(self.size.index()) << 3)
            | (u16::from(self.card_corner.index()) << 5)
            | (u16::from(self.pill_corner.index()) << 7)
    }

    /// The inverse of [`Self::pack`]; an index out of range is that field's default.
    pub fn unpack(b: u16) -> LibraryToastPrefs {
        let at = |shift: u16, mask: u16| ((b >> shift) & mask) as u8;
        LibraryToastPrefs {
            on: b & 1 == 0,
            grouping: ToastGrouping::from_index(at(1, 3)),
            size: ToastSize::from_index(at(3, 3)),
            card_corner: ToastCorner::from_index(at(5, 3)),
            pill_corner: ToastCorner::LADDER.get(at(7, 3) as usize).copied().unwrap_or(ToastCorner::BottomRight),
        }
    }

    /// `skip_serializing_if` needs a function.
    pub fn is_default(&self) -> bool {
        *self == Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_survives_the_live_cell() {
        for &grouping in ToastGrouping::LADDER {
            for &size in ToastSize::LADDER {
                for &card_corner in ToastCorner::LADDER {
                    for &pill_corner in ToastCorner::LADDER {
                        for on in [false, true] {
                            let v = LibraryToastPrefs { on, grouping, size, card_corner, pill_corner };
                            assert_eq!(LibraryToastPrefs::unpack(v.pack()), v);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_defaults_pack_to_the_live_cells_seed() {
        assert_eq!(LibraryToastPrefs::DEFAULT.pack(), 0b1_1010_0000);
    }

    #[test]
    fn an_absent_record_and_a_garbled_field_read_as_the_defaults() {
        let absent: LibraryToastPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(absent, LibraryToastPrefs::DEFAULT);
        let garbled: LibraryToastPrefs =
            serde_json::from_str(r#"{"on":"yes","grouping":"weekly","size":"all","card_corner":7,"pill_corner":"middle"}"#).unwrap();
        assert_eq!(garbled, LibraryToastPrefs::DEFAULT);
        let picked: LibraryToastPrefs = serde_json::from_str(r#"{"on":false,"grouping":"all","pill_corner":"top_left"}"#).unwrap();
        assert!(!picked.on);
        assert_eq!(picked.grouping, ToastGrouping::All);
        assert_eq!(picked.pill_corner, ToastCorner::TopLeft);
    }
}
