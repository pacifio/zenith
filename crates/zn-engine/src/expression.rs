/// The six expression dimensions derived from hand gestures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GestureType {
    #[default]
    None,
    Strike,
    Sway,
    Pulse,
    Glide,
    Press,
    Sculpt,
}

impl From<u8> for GestureType {
    fn from(v: u8) -> Self {
        match v {
            1 => Self::Strike,
            2 => Self::Sway,
            3 => Self::Pulse,
            4 => Self::Glide,
            5 => Self::Press,
            6 => Self::Sculpt,
            _ => Self::None,
        }
    }
}

impl From<GestureType> for u8 {
    fn from(g: GestureType) -> u8 {
        match g {
            GestureType::None => 0,
            GestureType::Strike => 1,
            GestureType::Sway => 2,
            GestureType::Pulse => 3,
            GestureType::Glide => 4,
            GestureType::Press => 5,
            GestureType::Sculpt => 6,
        }
    }
}
