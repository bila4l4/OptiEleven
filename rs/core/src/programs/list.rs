//! The programs that can be installed with one press. One version of each, the current one.

/// The `id` is the one of winget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
}

const fn app(id: &'static str, name: &'static str) -> App {
    App { id, name }
}

pub struct Group {
    pub name: &'static str,
    pub apps: &'static [App],
}

/// The packages of Riot are for one region: the name says which.
pub const GROUPS: [Group; 14] = [
    Group {
        name: "Juegos",
        apps: &[
            app("Valve.Steam", "Steam"),
            app("EpicGames.EpicGamesLauncher", "Epic Games Launcher"),
            app("GOG.Galaxy", "GOG Galaxy"),
            app("ElectronicArts.EADesktop", "EA app"),
            app("Ubisoft.Connect", "Ubisoft Connect"),
            app("Blizzard.BattleNet", "Battle.net"),
            app("Playnite.Playnite", "Playnite"),
            app("HeroicGamesLauncher.HeroicGamesLauncher", "Heroic Games Launcher"),
            app("Overwolf.CurseForge", "CurseForge"),
            app("Modrinth.ModrinthApp", "Modrinth App"),
            app("RiotGames.Valorant.EU", "Valorant (Riot Client, EU)"),
            app("RiotGames.LeagueOfLegends.EUW", "League of Legends (EUW)"),
            app("Mojang.MinecraftLauncher", "Minecraft Launcher"),
            app("Roblox.Roblox", "Roblox"),
            app("RockstarGames.Launcher", "Rockstar Games Launcher"),
            app("Amazon.Games", "Amazon Games"),
            app("ItchIo.Itch", "itch.io"),
            app("PrismLauncher.PrismLauncher", "Prism Launcher"),
        ],
    },
    Group {
        name: "Periféricos",
        apps: &[
            app("Logitech.GHUB", "Logitech G HUB"),
            app("Corsair.iCUE.5", "Corsair iCUE"),
            app("SteelSeries.GG", "SteelSeries GG"),
        ],
    },
    Group {
        name: "Navegadores",
        apps: &[
            app("Google.Chrome", "Chrome"),
            app("Mozilla.Firefox", "Firefox"),
            app("Brave.Brave", "Brave"),
            app("Opera.OperaGX", "Opera GX"),
            app("Opera.Opera", "Opera"),
            app("Vivaldi.Vivaldi", "Vivaldi"),
        ],
    },
    Group {
        name: "Chat y llamadas",
        apps: &[
            app("Discord.Discord", "Discord"),
            app("TeamSpeakSystems.TeamSpeakClient", "TeamSpeak"),
            app("Telegram.TelegramDesktop", "Telegram"),
            app("OpenWhisperSystems.Signal", "Signal"),
            app("Zoom.Zoom", "Zoom"),
            app("Microsoft.Teams", "Teams"),
            app("SlackTechnologies.Slack", "Slack"),
            app("Mozilla.Thunderbird", "Thunderbird"),
        ],
    },
    Group {
        name: "Grabar y streaming",
        apps: &[
            app("OBSProject.OBSStudio", "OBS Studio"),
            app("Parsec.Parsec", "Parsec"),
            app("ShareX.ShareX", "ShareX"),
            app("Greenshot.Greenshot", "Greenshot"),
            app("Skillbrains.Lightshot", "Lightshot"),
            app("KDE.Kdenlive", "Kdenlive"),
            app("HandBrake.HandBrake", "HandBrake"),
        ],
    },
    Group {
        name: "Música y vídeo",
        apps: &[
            app("Spotify.Spotify", "Spotify"),
            app("VideoLAN.VLC", "VLC"),
            app("shinchiro.mpv", "mpv"),
            app("AIMP.AIMP", "AIMP"),
            app("PeterPawlowski.foobar2000", "foobar2000"),
            app("Audacity.Audacity", "Audacity"),
            app("CodecGuide.K-LiteCodecPack.Standard", "K-Lite Codecs"),
            app("Plex.Plex", "Plex"),
            app("Apple.iTunes", "iTunes"),
        ],
    },
    Group {
        name: "Imagen y diseño",
        apps: &[
            app("dotPDN.PaintDotNet", "Paint.NET"),
            app("GIMP.GIMP.3", "GIMP"),
            app("KDE.Krita", "Krita"),
            app("Inkscape.Inkscape", "Inkscape"),
            app("BlenderFoundation.Blender", "Blender"),
            app("IrfanSkiljan.IrfanView", "IrfanView"),
        ],
    },
    Group {
        name: "Documentos",
        apps: &[
            app("TheDocumentFoundation.LibreOffice", "LibreOffice"),
            app("SumatraPDF.SumatraPDF", "SumatraPDF"),
            app("Adobe.Acrobat.Reader.64-bit", "Adobe Acrobat Reader"),
            app("Foxit.FoxitReader", "Foxit PDF Reader"),
            app("Notion.Notion", "Notion"),
            app("Obsidian.Obsidian", "Obsidian"),
            app("Notepad++.Notepad++", "Notepad++"),
        ],
    },
    Group {
        name: "Seguridad",
        apps: &[
            app("Malwarebytes.Malwarebytes", "Malwarebytes"),
            app("Bitwarden.Bitwarden", "Bitwarden"),
            app("KeePassXCTeam.KeePassXC", "KeePassXC"),
            app("AgileBits.1Password", "1Password"),
            app("Proton.ProtonVPN", "Proton VPN"),
            app("NordSecurity.NordVPN", "NordVPN"),
        ],
    },
    Group {
        name: "Archivos y nube",
        apps: &[
            app("7zip.7zip", "7-Zip"),
            app("RARLab.WinRAR", "WinRAR"),
            app("voidtools.Everything", "Everything"),
            app("qBittorrent.qBittorrent", "qBittorrent"),
            app("Google.GoogleDrive", "Google Drive"),
            app("Dropbox.Dropbox", "Dropbox"),
            app("WinDirStat.WinDirStat", "WinDirStat"),
            app("CodeSector.TeraCopy", "TeraCopy"),
        ],
    },
    Group {
        name: "Utilidades",
        apps: &[
            app("Microsoft.PowerToys", "PowerToys"),
            app("AnyDesk.AnyDesk", "AnyDesk"),
            app("TeamViewer.TeamViewer", "TeamViewer"),
            app("Tailscale.Tailscale", "Tailscale"),
            app("WireGuard.WireGuard", "WireGuard"),
            app("RevoUninstaller.RevoUninstaller", "Revo Uninstaller"),
            app("Rufus.Rufus", "Rufus"),
            app("File-New-Project.EarTrumpet", "EarTrumpet"),
            app("CharlesMilette.TranslucentTB", "TranslucentTB"),
            app("Flow-Launcher.Flow-Launcher", "Flow Launcher"),
            app("rocksdanister.LivelyWallpaper", "Lively Wallpaper"),
            app("Google.EarthPro", "Google Earth Pro"),
        ],
    },
    Group {
        name: "Monitorización",
        apps: &[
            app("Guru3D.Afterburner", "MSI Afterburner"),
            app("REALiX.HWiNFO", "HWiNFO"),
            app("CPUID.HWMonitor", "HWMonitor"),
            app("CPUID.CPU-Z", "CPU-Z"),
            app("TechPowerUp.GPU-Z", "GPU-Z"),
            app("CrystalDewWorld.CrystalDiskInfo", "CrystalDiskInfo"),
        ],
    },
    Group {
        name: "Programación",
        apps: &[
            app("Microsoft.VisualStudioCode", "Visual Studio Code"),
            app("Git.Git", "Git"),
            app("GitHub.GitHubDesktop", "GitHub Desktop"),
            app("Python.Python.3.13", "Python 3"),
            app("OpenJS.NodeJS.LTS", "Node.js LTS"),
            app("Docker.DockerDesktop", "Docker Desktop"),
            app("PuTTY.PuTTY", "PuTTY"),
        ],
    },
    Group {
        name: "Componentes para juegos",
        apps: &[
            app("Microsoft.VCRedist.2015+.x64", "Visual C++ Redistributable"),
            app("Microsoft.DirectX", "DirectX (runtime clásico)"),
            app("Microsoft.DotNet.DesktopRuntime.8", ".NET Desktop Runtime"),
            app("Oracle.JavaRuntimeEnvironment", "Java"),
        ],
    },
];

pub fn all() -> impl Iterator<Item = &'static App> {
    GROUPS.iter().flat_map(|group| group.apps)
}

pub fn find(id: &str) -> Option<&'static App> {
    all().find(|app| app.id == id)
}
