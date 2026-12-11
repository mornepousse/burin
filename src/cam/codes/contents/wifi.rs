//! A Wi-Fi network to join.

use super::{escaped, ContentError};
use crate::base::formula::has_marks;

/// What must not be written as it is.
const SIGNS: &str = "\\;,:\"";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WifiSecurity {
    /// WPA, WPA2 or WPA3: nearly all of them.
    #[default]
    Wpa,
    /// The old one.
    Wep,
    /// No password.
    Open,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    pub name: String,
    pub password: String,
    pub security: WifiSecurity,
    /// The network doesn't show itself.
    pub hidden: bool,
}

impl Wifi {
    pub fn text(&self) -> Result<String, ContentError> {
        if self.name.is_empty() {
            return Err(ContentError::Network);
        }
        let (security, least) = match self.security {
            WifiSecurity::Wpa => ("WPA", 8),
            WifiSecurity::Wep => ("WEP", 5),
            WifiSecurity::Open => ("nopass", 0),
        };
        if self.password.chars().count() < least && !has_marks(&self.password) {
            return Err(ContentError::Password);
        }
        let mut out = format!("WIFI:T:{security};S:{};", escaped(&self.name, SIGNS));
        if least > 0 {
            out.push_str(&format!("P:{};", escaped(&self.password, SIGNS)));
        }
        if self.hidden {
            out.push_str("H:true;");
        }
        out.push(';');
        Ok(out)
    }
}
