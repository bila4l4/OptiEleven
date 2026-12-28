//! Retired tweaks of the memory, the network cards and the graphics card. Only their undo is left.

use serde_json::Value;

use super::only_undo;
use crate::engine::{Change, Special, reg_text, short_key};
use crate::store::Backup;
use crate::system::{Error, Level, RegState, Result, System};

pub struct MemoryCompression;

impl Special for MemoryCompression {
    fn check(&self, _: &dyn System, backup: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(backup.is_some()))
    }

    fn apply(&self, _: &mut dyn System, _: &mut Value) -> Result<()> {
        only_undo()
    }

    fn undo(&self, sys: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        sys.set_memory_compression(true)
    }
}

/// Values in keys that depend on the PC. The copy has each one, in `States`.
pub struct Values {
    /// The keys it could write. `*` is one step of the path.
    keys: &'static str,
    names: &'static [&'static str],
}

pub const NAGLE: Values = Values {
    keys: r"HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\*",
    names: &["TcpAckFrequency", "TCPNoDelay"],
};
pub const MSI: Values = Values {
    keys: r"HKLM:\SYSTEM\CurrentControlSet\Enum\PCI\*\*\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties",
    names: &["MSISupported"],
};

impl Values {
    fn is_own(&self, state: &RegState) -> bool {
        let (path, keys) = (state.path.split('\\'), self.keys.split('\\'));
        path.clone().count() == keys.clone().count()
            && path.zip(keys).all(|(a, b)| b == "*" || a.eq_ignore_ascii_case(b))
            && self.names.iter().any(|name| name.eq_ignore_ascii_case(&state.name))
    }
}

/// PowerShell writes a list of one as the thing alone.
fn states(backup: Option<&Backup>) -> Result<Vec<RegState>> {
    let list = match backup.and_then(|b| b.custom.get("States")) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(list)) => list.clone(),
        Some(one) => vec![one.clone()],
    };
    list.into_iter()
        .filter(|state| !state.is_null())
        .map(|state| {
            serde_json::from_value(state)
                .map_err(|e| Error::new(format!("La copia de deshacer no se entiende: {e}")))
        })
        .collect()
}

impl Special for Values {
    fn check(&self, _: &dyn System, backup: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(backup.is_some()))
    }

    fn apply(&self, _: &mut dyn System, _: &mut Value) -> Result<()> {
        only_undo()
    }

    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()> {
        for state in states(backup)? {
            if !self.is_own(&state) {
                let text = format!(
                    "Copia de deshacer: se ignora {}\\{}, que este ajuste no cambia",
                    state.path, state.name
                );
                sys.log(Level::Warn, &text);
                continue;
            }
            match state.kind {
                Some(kind) if state.exists => {
                    sys.set_reg(&state.path, &state.name, &state.value, kind)?;
                }
                _ => sys.delete_reg(&state.path, &state.name)?,
            }
        }
        Ok(())
    }

    fn changes(&self, sys: &dyn System, backup: Option<&Backup>, _: bool) -> Vec<Change> {
        let states = states(backup).unwrap_or_default();
        let own = states.into_iter().filter(|state| self.is_own(state));
        own.filter_map(|state| {
            let now = sys.reg(&state.path, &state.name).ok()?;
            Some(Change {
                what: format!("{}\\{}", short_key(&state.path), state.name),
                before: reg_text(&now),
                after: reg_text(&state),
            })
        })
        .collect()
    }
}
