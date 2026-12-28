//! Apps that go away. None of them comes back by undoing: they are in the Store.

use serde_json::Value;

use super::only_undo;
use crate::engine::{Change, Special};
use crate::store::Backup;
use crate::system::{Error, Result, System};

pub struct Apps(&'static [&'static str]);

/// Not here, on purpose, because this removes for every account and cannot be undone: Get Help (the Windows
/// troubleshooters open in it), Quick Assist, Family; Teams, the new Outlook and To Do, which people use daily; and the
/// sponsored apps of others, which cannot be told from one that someone installed on purpose.
pub const DEBLOAT: Apps = Apps(&[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.BingSearch",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.WindowsFeedbackHub",
    "Clipchamp.Clipchamp",
    "Microsoft.PowerAutomateDesktop",
    "Microsoft.Copilot",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.WindowsMaps",
    "Microsoft.549981C3F5F10",
    "Microsoft.People",
    "Microsoft.ZuneVideo",
    "Microsoft.Windows.DevHome",
    "Microsoft.WindowsCommunicationsApps",
    "Microsoft.SkypeApp",
    "Microsoft.MixedReality.Portal",
    "Microsoft.Microsoft3DViewer",
    "Microsoft.Print3D",
    "Microsoft.MSPaint",
    "Microsoft.Office.OneNote",
    "Microsoft.Wallet",
    "Microsoft.Messaging",
    "Microsoft.OneConnect",
    "Microsoft.BingFinance",
    "Microsoft.BingSports",
    "Microsoft.BingTranslator",
    "Microsoft.BingFoodAndDrink",
    "Microsoft.BingHealthAndFitness",
    "Microsoft.BingTravel",
    "Microsoft.News",
    "Microsoft.Windows.Ai.Copilot.Provider",
    "MicrosoftWindows.Client.WebExperience",
    "Microsoft.StartExperiencesApp",
    "Microsoft.Edge.GameAssist",
]);
pub const PHONE: Apps = Apps(&["Microsoft.YourPhone", "MicrosoftWindows.CrossDevice"]);
pub const XBOX: Apps = Apps(&[
    "Microsoft.GamingApp",
    "Microsoft.XboxApp",
    "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxSpeechToTextOverlay",
    "Microsoft.Xbox.TCUI",
    "Microsoft.XboxGameCallableUI",
]);

impl Apps {
    /// Those of the list that are installed.
    fn present(&self, sys: &dyn System) -> Result<Vec<&'static str>> {
        let installed = sys.apps()?;
        let is_there = |name: &&str| installed.iter().any(|app| app.eq_ignore_ascii_case(name));
        Ok(self.0.iter().copied().filter(is_there).collect())
    }
}

impl Special for Apps {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(self.present(sys)?.is_empty()))
    }

    /// The whole list, not only what this account has: another one may have the rest.
    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        let stay = sys.remove_apps(self.0)?;
        if stay.is_empty() {
            return Ok(());
        }
        let why: Vec<_> = stay.into_iter().map(|e| e.message).collect();
        Err(Error::new(why.join("\n")))
    }

    fn undo(&self, _: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        Ok(())
    }

    fn changes(&self, sys: &dyn System, _: Option<&Backup>, undo: bool) -> Vec<Change> {
        if undo {
            return Vec::new();
        }
        let present = self.present(sys).unwrap_or_default();
        let change = |name| Change {
            what: format!("appx {name}"),
            before: "instalada".into(),
            after: "eliminada".into(),
        };
        present.into_iter().map(change).collect()
    }
}

pub struct OneDrive;

impl Special for OneDrive {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(!sys.has_onedrive()))
    }

    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        match sys.onedrive_block() {
            Some(why) => Err(Error::new(why)),
            None => sys.remove_onedrive(),
        }
    }

    fn undo(&self, _: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        Ok(())
    }

    fn changes(&self, sys: &dyn System, _: Option<&Backup>, undo: bool) -> Vec<Change> {
        if undo || !sys.has_onedrive() {
            return Vec::new();
        }
        let (before, after) = ("instalado".into(), "desinstalado".into());
        vec![Change { what: "OneDrive".into(), before, after }]
    }
}

/// Retired: old Windows components. They come back in Settings, not from here.
pub struct Components;

impl Special for Components {
    fn check(&self, _: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(None)
    }

    fn apply(&self, _: &mut dyn System, _: &mut Value) -> Result<()> {
        only_undo()
    }

    fn undo(&self, _: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        Ok(())
    }
}

/// Retired. Undo lets Windows bring Edge back.
pub struct Edge;

impl Special for Edge {
    fn check(&self, _: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(None)
    }

    fn apply(&self, _: &mut dyn System, _: &mut Value) -> Result<()> {
        only_undo()
    }

    fn undo(&self, sys: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        sys.delete_reg(r"HKLM:\SOFTWARE\Microsoft\EdgeUpdate", "DoNotUpdateToEdgeWithChromium")
    }
}
