//! Games: the covers with the quality that this PC can give, and the page of one game.

use std::rc::Rc;

use optieleven_app::edition::STORE;
use optieleven_app::games::{
    About, COVER, Card, GameMessage, PLACE, SETTINGS, Search, Who, holds_back, in_a_row,
    setting_id, setting_words, tidy, verdict,
};
use optieleven_app::net::NetError;
use optieleven_app::picture::Picture;
use optieleven_app::play::GameTab;
use optieleven_app::state::{Message, Page};
use optieleven_core::games::answer::{Answer, Line, Part, Quality};
use optieleven_core::games::requirements::Needs;
use optieleven_core::games::settings::Setting;
use optieleven_core::games::steam::Details;
use windows_reactor::*;

use super::optimize::{problem, switch};
use super::shell::Event;
use super::{Look, card, page_head, parts_of, play, quiet, strong, title};

const QUALITIES: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::VeryHigh];

fn does(look: &Look, message: GameMessage) -> Callback<()> {
    look.does(Message::Games(message))
}

pub fn page(look: &Look) -> View {
    let tab = look.state.play().tab();
    if let (GameTab::Mine, Some(game)) = (tab, look.state.games().opened()) {
        return one(look, game);
    }
    let mut parts =
        vec![KeyedView::new("title", page_head(look)), KeyedView::new("tabs", parts_of(look))];
    match tab {
        GameTab::Mine => all(look, &mut parts),
        GameTab::Session => play::session(look, &mut parts),
        GameTab::Fps => play::fps(look, &mut parts),
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

// ---------- the covers

fn all(look: &Look, parts: &mut Vec<KeyedView>) {
    let games = look.state.games();
    parts.push(KeyedView::new("tools", tools(look)));
    if look.state.settings().steam.is_none() {
        parts.push(KeyedView::new("permission", permission(look, true)));
    }
    if let Some((text, found)) = games.found() {
        let close = Button::new()
            .on_click(does(look, GameMessage::CloseSearch))
            .content(look.t("Ver mis juegos"))
            .horizontal_alignment(HorizontalAlignment::Left);
        parts.push(KeyedView::new("close", close));
        parts.push(KeyedView::new(
            "wanted",
            strong(look.state.with("Resultados de «{0}»", &[text])),
        ));
        parts.push(KeyedView::new("found", results(look, found)));
    } else {
        match games.cards() {
            None => parts.push(KeyedView::new("wait", ring())),
            Some([]) => {
                let text = look.t("No se ha encontrado ningún juego de Steam, Epic o GOG.");
                let more = look.t("Busca uno por su nombre, o añade el .exe de uno que tengas.");
                let none = StackPanel::new().spacing(2.0).children((strong(text), quiet(more)));
                parts.push(KeyedView::new("none", card(none)));
            }
            Some(cards) => {
                let what =
                    look.t("En cada portada, la calidad que puede dar este PC. Es una estimación.");
                parts.push(KeyedView::new("what", quiet(what)));
                parts.push(KeyedView::new("cards", grid(look, cards)));
            }
        }
    }
}

fn tools(look: &Look) -> View {
    let name = look.t("Buscar otro juego");
    let search = AutoSuggestBox::new()
        .placeholder_text(name.clone())
        .automation_name(name)
        .automation_id("game-search")
        .query_icon(Symbol::Find)
        .text(look.state.games().typed())
        .on_text_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Games(GameMessage::Type(text.to_string())))
        }))
        .on_query_submitted(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Games(GameMessage::Search(text.to_string())))
        }))
        .width(if look.narrow { 220.0 } else { 320.0 })
        .horizontal_alignment(HorizontalAlignment::Left);
    let add = Button::new()
        .on_click(does(look, GameMessage::Add))
        .content(look.t("Añadir un juego de este PC"));
    let orientation = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    StackPanel::new().orientation(orientation).spacing(8.0).children((search, add)).into()
}

/// Asked where it is needed, and never over what the person is doing.
fn permission(look: &Look, first: bool) -> View {
    let text = look.t("¿Puede OptiEleven buscar portadas en Internet?");
    let more = look.t(
        "Así salen las portadas y lo que pide cada juego. A Steam y a GOG solo se les envía el nombre o el número del juego, nunca las piezas de tu PC.",
    );
    let yes = Button::new()
        .style(ButtonStyle::Accent)
        .on_click(does(look, GameMessage::Allow(true)))
        .content(look.t("Permitir"));
    let mut buttons = vec![KeyedView::new("yes", yes)];
    if first {
        let no = Button::new().on_click(does(look, GameMessage::Allow(false)));
        buttons.push(KeyedView::new("no", no.content(look.t("No permitir"))));
    }
    let buttons =
        StackPanel::new().orientation(Orientation::Horizontal).spacing(8.0).keyed_children(buttons);
    card(
        StackPanel::new().spacing(10.0).children((
            StackPanel::new().spacing(2.0).children((strong(text), quiet(more))),
            buttons,
        )),
    )
    .into()
}

fn results(look: &Look, found: &Search) -> View {
    match found {
        Search::Asking => ring(),
        Search::Found(cards) if cards.is_empty() => {
            quiet(look.t("Steam no tiene ningún juego con ese nombre.")).into()
        }
        Search::Found(cards) => grid(look, cards),
        Search::Failed(error) => failed(look, *error),
    }
}

fn failed(look: &Look, error: NetError) -> View {
    if !look.state.games().allowed() {
        return permission(look, false);
    }
    let again = Button::new()
        .on_click(does(look, GameMessage::Retry))
        .content(look.t("Probar otra vez"))
        .horizontal_alignment(HorizontalAlignment::Left);
    let why = strong(look.t(error.why())).automation_live_setting(AutomationLiveSetting::Polite);
    card(StackPanel::new().spacing(10.0).children((why, again))).into()
}

fn ring() -> View {
    ProgressRing::new()
        .is_active(true)
        .width(28.0)
        .height(28.0)
        .horizontal_alignment(HorizontalAlignment::Left)
        .into()
}

/// In rows that are only there while they are on the screen: each picture takes a megabyte, and a
/// person can have hundreds of games.
fn grid(look: &Look, cards: &[Card]) -> View {
    let count = in_a_row(look.room);
    // the last one of a line ends where the page does
    let left = look.room + 20.0 - count as f64 * PLACE.0;
    let space = if cards.len() < count || count < 2 { 0.0 } else { left / (count - 1) as f64 };
    let space = space.floor().max(0.0);
    let rows = cards.chunks(count).enumerate().map(|(row, cards)| {
        let cards = cards.iter().map(|card| {
            let place =
                // more with the large text of Windows
                Border::new().width(PLACE.0).min_height(PLACE.1).padding(Thickness::uniform(1.0));
            KeyedView::new(card.id.clone(), place.content(one_tile(look, card)))
        });
        let cards = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(space)
            .keyed_children(cards);
        KeyedView::new(format!("row {row}"), cards)
    });
    // the covers start where the texts start
    ItemsRepeater::new().items(rows).margin(Thickness::new(-10.0, 0.0, -10.0, 0.0)).into()
}

/// Only the cover, for the first page. A click opens the page of the game.
pub fn one_cover(look: &Look, card: &Card) -> View {
    let picture = cover(look.state.games().cover(&card.id), &card.name, COVER);
    let open = Message::Games(GameMessage::Open(card.id.clone()));
    let opens =
        look.context.callback(move |()| Event::Both(Message::Go(Page::Games), Some(open.clone())));
    Button::new()
        .style(ButtonStyle::Subtle)
        .padding(Thickness::uniform(8.0))
        .on_click(opens)
        .automation_name(card.name.clone())
        .content(picture)
        .tooltip(card.name.clone())
}

fn one_tile(look: &Look, card: &Card) -> View {
    let games = look.state.games();
    let known = games.about(&card.id);
    let quality = games.quality(&card.id);
    let [long, short] = verdict(quality);
    let (mark, spoken): (View, String) = match known {
        Some(About::Answer { .. }) => (bars(look, quality, short), look.t(long)),
        Some(About::Asking) => (small(look.t("Mirando…")), look.t("Mirando…")),
        Some(About::Nothing) => (small(look.t(verdict(None)[1])), look.t(verdict(None)[0])),
        Some(About::Failed(_)) | None => (small(String::new()), String::new()),
    };
    let name = TextBlock::new()
        .text(card.name.clone())
        .font_size(13.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .max_lines(1)
        .text_trimming(TextTrimming::CharacterEllipsis);
    let picture = cover(games.cover(&card.id), &card.name, COVER);
    let inside = StackPanel::new().spacing(5.0).width(COVER.0).children((picture, name, mark));
    let spoken =
        if spoken.is_empty() { card.name.clone() } else { format!("{}. {spoken}", card.name) };
    Button::new()
        .style(ButtonStyle::Subtle)
        .padding(Thickness::new(8.0, 8.0, 8.0, 6.0))
        .on_click(does(look, GameMessage::Open(card.id.clone())))
        .automation_name(spoken)
        .automation_id(card.id.clone())
        .content(inside)
        .tooltip(card.name.clone())
}

/// One of the drawings of Windows.
fn glyph(which: &str, size: f64) -> TextBlock {
    TextBlock::new().text(which).font_family("Segoe Fluent Icons").font_size(size)
}

fn small(text: String) -> View {
    TextBlock::new().text(text).font_size(12.0).opacity(0.78).into()
}

/// Four little bars and their word: the colour never says it alone.
fn bars(look: &Look, quality: Option<Quality>, word: &str) -> View {
    let bars = QUALITIES.map(|one| {
        let full = quality.is_some_and(|quality| quality >= one);
        let bar = Border::new().width(16.0).height(4.0).corner_radius(2.0);
        let bar =
            if full { bar.background(ThemeBrush::Accent) } else { bar.background(empty(look)) };
        KeyedView::new(format!("{one:?}"), bar)
    });
    let bars = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(3.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(bars);
    let word = small(look.t(word));
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((bars, word))
        .into()
}

fn empty(look: &Look) -> Color {
    let tone = if look.dark { 255 } else { 0 };
    Color::argb(46, tone, tone, tone)
}

/// The picture, or its name on a colour that is always the same for the same game.
pub fn cover(picture: Option<&Picture>, name: &str, (width, height): (f64, f64)) -> View {
    const COLORS: [(u8, u8, u8); 6] =
        [(38, 70, 83), (92, 52, 86), (52, 84, 62), (120, 66, 44), (54, 62, 110), (110, 44, 58)];
    let place = Border::new().width(width).height(height).corner_radius(6.0);
    match picture {
        Some(picture) => {
            let image = Image::new().stretch(Stretch::UniformToFill);
            place.content(image.source_data(EncodedImage::new(picture.image.clone()))).into()
        }
        None => {
            let sum =
                name.bytes().fold(0_usize, |sum, byte| sum.wrapping_mul(31) + usize::from(byte));
            let (r, g, b) = COLORS[sum % COLORS.len()];
            let name = TextBlock::new()
                .text(name)
                .font_family("Segoe UI Variable Display")
                .font_size(width / 8.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(Color::rgb(255, 255, 255))
                .text_wrapping(TextWrapping::Wrap)
                .max_lines(5)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .margin(12.0)
                .vertical_alignment(VerticalAlignment::Bottom);
            let mark = glyph("\u{E7FC}", width / 2.2)
                .foreground(Color::argb(70, 255, 255, 255))
                .margin(12.0)
                .horizontal_alignment(HorizontalAlignment::Right);
            let both = Grid::new().children((mark, name));
            place.background(Color::rgb(r, g, b)).content(both).into()
        }
    }
}

// ---------- one game

fn one(look: &Look, game: &Card) -> View {
    let games = look.state.games();
    let back = Button::new()
        .style(ButtonStyle::Subtle)
        .on_click(does(look, GameMessage::Back))
        .automation_id("games-back")
        .automation_name(look.t("Volver a Juegos"))
        .content(
            StackPanel::new().orientation(Orientation::Horizontal).spacing(8.0).children((
                glyph(
                    if look.state.words().right_to_left() { "\u{E72A}" } else { "\u{E72B}" },
                    13.0,
                )
                .vertical_alignment(VerticalAlignment::Center),
                TextBlock::new().text(look.t("Volver a Juegos")),
            )),
        )
        .horizontal_alignment(HorizontalAlignment::Left)
        .margin(Thickness::new(-10.0, 0.0, 0.0, 0.0));
    let mut parts = vec![KeyedView::new("back", back), KeyedView::new("top", top(look, game))];
    match games.about(&game.id) {
        Some(About::Answer { details, answer }) => {
            parts.push(KeyedView::new("lines", lines(look, details, answer)));
            parts.push(KeyedView::new("whole", whole(look, details)));
        }
        Some(About::Failed(error)) => parts.push(KeyedView::new("failed", failed(look, *error))),
        None => parts.push(KeyedView::new("permission", permission(look, false))),
        Some(About::Asking | About::Nothing) => {}
    }
    if let Some(settings) = settings(look, game) {
        parts.push(KeyedView::new("settings", settings));
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

/// The picture, the name and the answer, on the colour of the game.
fn top(look: &Look, game: &Card) -> View {
    let games = look.state.games();
    let picture = games.cover(&game.id);
    let wide = games.wide(&game.id);
    let about = games.about(&game.id);
    let mut texts =
        vec![KeyedView::new("name", title(game.name.clone()).text_wrapping(TextWrapping::Wrap))];
    let answer = |text: String| {
        TextBlock::new()
            .text(text)
            .font_size(18.0)
            .font_weight(FontWeight::SEMI_BOLD)
            .text_wrapping(TextWrapping::Wrap)
            .automation_live_setting(AutomationLiveSetting::Polite)
    };
    match about {
        Some(About::Answer { answer: found, .. }) => {
            let [long, short] = verdict(found.quality);
            texts.push(KeyedView::new("answer", answer(look.t(long))));
            texts.push(KeyedView::new("why", quiet(look.t(holds_back(found)))));
            texts.push(KeyedView::new("bars", bars(look, found.quality, short)));
        }
        Some(About::Asking) => {
            texts.push(KeyedView::new("answer", answer(look.t("Mirando lo que pide…"))));
        }
        Some(About::Nothing) => {
            texts.push(KeyedView::new(
                "answer",
                answer(look.t("Steam no dice lo que pide este juego")),
            ));
        }
        Some(About::Failed(_)) | None => {}
    }
    let mut buttons = Vec::new();
    if let (Who::Steam(id), Some(_)) = (&game.who, &game.game) {
        let play = Button::new()
            .style(ButtonStyle::Accent)
            .on_click(does(look, GameMessage::Play(*id)))
            .content(look.t("Jugar"));
        buttons.push(KeyedView::new("play", play));
    }
    if let Some(link) = games.link(game) {
        let word =
            if matches!(game.who, Who::Known(_)) { "Ver su página" } else { "Ver en Steam" };
        let button = Button::new().on_click(does(look, GameMessage::Browse(link)));
        buttons.push(KeyedView::new("link", button.content(look.t(word))));
    }
    if game.game.as_ref().is_some_and(|game| game.by_hand) {
        let button = Button::new().on_click(does(look, GameMessage::Forget(game.id.clone())));
        buttons.push(KeyedView::new("forget", button.content(look.t("Quitar de la lista"))));
    }
    if !buttons.is_empty() {
        let buttons = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .margin(Thickness::new(0.0, 6.0, 0.0, 0.0))
            .keyed_children(buttons);
        texts.push(KeyedView::new("buttons", buttons));
    }
    let texts = StackPanel::new()
        .spacing(6.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(texts);
    let first: View =
        if look.narrow { Border::new().into() } else { cover(picture, &game.name, (120.0, 180.0)) };
    let below = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(if look.narrow { 0.0 } else { 20.0 })
        .margin(18.0)
        .children((first, texts))
        .grid_row(1);
    let above: View = match wide {
        Some(wide) => Border::new()
            .height(if look.narrow { 130.0 } else { 220.0 })
            .corner_radius(CornerRadius::new(8.0, 8.0, 0.0, 0.0))
            .content(
                Image::new()
                    .stretch(Stretch::UniformToFill)
                    .source_data(EncodedImage::new(wide.image.clone())),
            )
            .into(),
        None => Border::new().into(),
    };
    let color = picture.or(wide).map_or_else(
        || Color::argb(20, 128, 128, 128),
        |picture| {
            let (r, g, b) = picture.color;
            // soft enough for the text of either theme
            Color::argb(if look.dark { 84 } else { 52 }, r, g, b)
        },
    );
    Border::new()
        .background(color)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .content(Grid::new().rows([GridLength::Auto, GridLength::Auto]).children((above, below)))
        .into()
}

fn part_name(part: Part) -> &'static str {
    match part {
        Part::Gpu => "Gráfica",
        Part::Cpu => "Procesador",
        Part::Ram => "Memoria",
        Part::Windows => "Windows",
    }
}

fn gigabytes(look: &Look, bytes: u64) -> String {
    let text = format!("{} GB", (bytes as f64 / f64::from(1 << 30)).round());
    // inside a text in Arabic, the number and its unit keep their order
    if look.state.words().right_to_left() { format!("\u{2066}{text}\u{2069}") } else { text }
}

/// This PC against what the game asks for, part by part.
fn lines(look: &Look, details: &Details, answer: &Answer) -> View {
    let asks = details.asks();
    let wanted = asks.rec.as_ref().unwrap_or(&asks.min);
    let rows = answer
        .lines
        .iter()
        // the Windows of the person is only worth a line when it is not enough
        .filter(|line| line.part != Part::Windows || line.cap == Some(Quality::NotEnough))
        .map(|line| (format!("{:?}", line.part), compare(look, line, wanted, asks.rec.is_some())));
    let rows: Vec<(String, View)> = rows.collect();
    let mut parts = vec![KeyedView::new("parts", beside(look, rows))];
    if let Some(disk) = answer.disk {
        let free = look.state.games().free();
        let text = match free {
            Some(free) if free < disk => look.state.with(
                "Pide {0} libres, y el disco con más sitio tiene {1}.",
                &[&gigabytes(look, disk), &gigabytes(look, free)],
            ),
            _ => look.state.with("Ocupa {0}.", &[&gigabytes(look, disk)]),
        };
        parts.push(KeyedView::new("disk", quiet(text)));
    }
    let what =
        look.t("Es una estimación con los requisitos que publica el estudio, no una medida.");
    parts.push(KeyedView::new("what", quiet(what)));
    card(StackPanel::new().spacing(16.0).keyed_children(parts)).into()
}

/// Side by side when there is room, so that all of it is seen at once.
fn beside(look: &Look, parts: Vec<(String, View)>) -> View {
    if look.narrow {
        let parts = parts.into_iter().map(|(key, part)| KeyedView::new(key, part));
        return StackPanel::new().spacing(16.0).keyed_children(parts).into();
    }
    let columns = vec![GridLength::STAR; parts.len()];
    let place = |((key, part), column)| {
        KeyedView::new(key, Border::new().grid_column(column).content(part))
    };
    let parts = parts.into_iter().zip(0..).map(place);
    Grid::new().columns(columns).column_spacing(28.0).keyed_children(parts).into()
}

fn compare(look: &Look, line: &Line, wanted: &Needs, recommended: bool) -> View {
    let pc = look.state.games().pc();
    let (mine, asked) = match line.part {
        Part::Gpu => {
            let asked = wanted.gpu.as_deref().map(tidy);
            (tidy(&pc.gpu), asked.or_else(|| wanted.vram.map(|bytes| gigabytes(look, bytes))))
        }
        Part::Cpu => (tidy(&pc.cpu), wanted.cpu.as_deref().map(tidy)),
        Part::Ram => (gigabytes(look, pc.ram), wanted.ram.map(|bytes| gigabytes(look, bytes))),
        Part::Windows => {
            (pc.windows.to_string(), wanted.windows.map(|windows| windows.to_string()))
        }
    };
    let value = if recommended { line.rec.or(line.min) } else { line.min };
    let most = line.mine.unwrap_or(0.0).max(value.unwrap_or(0.0)).max(1.0);
    let known = line.mine.is_some() && value.is_some();
    let name = look.t(part_name(line.part));
    let bar = |whose: &str, text: String, value: Option<f64>, accent: bool| {
        let share = value.unwrap_or(0.0) / most;
        let fill = Border::new().corner_radius(3.0).height(6.0);
        let fill = if accent {
            fill.background(ThemeBrush::Accent)
        } else {
            let tone = if look.dark { 200 } else { 90 };
            fill.background(Color::argb(200, tone, tone, tone))
        };
        let track = Grid::new()
            .columns([
                GridLength::Star(share.max(0.001)),
                GridLength::Star((1.0 - share).max(0.001)),
            ])
            .children((fill,));
        let track =
            Border::new().background(empty(look)).corner_radius(3.0).height(6.0).content(track);
        let text = TextBlock::new()
            .text(format!("{}: {text}", look.t(whose)))
            .font_size(13.0)
            .max_lines(2)
            .text_wrapping(TextWrapping::Wrap)
            .text_trimming(TextTrimming::CharacterEllipsis);
        // a bar without the other one to compare says nothing true
        let track = known.then(|| KeyedView::new("bar", track));
        let parts = std::iter::once(KeyedView::new("text", text)).chain(track);
        StackPanel::new().spacing(4.0).keyed_children(parts)
    };
    let unknown = || look.t("no se sabe");
    let mine = if mine.is_empty() { unknown() } else { mine };
    let whose = if recommended { "Recomendado" } else { "Mínimo" };
    StackPanel::new()
        .spacing(6.0)
        .children((
            strong(name),
            bar("Tu PC", mine, line.mine, true),
            bar(whose, asked.unwrap_or_else(unknown), value, false),
        ))
        .into()
}

/// What the studio wrote, for who wants to read it.
fn whole(look: &Look, details: &Details) -> View {
    let mut parts = Vec::new();
    for (name, text) in [("Mínimo", &details.min), ("Recomendado", &details.rec)] {
        if !text.is_empty() {
            let text = quiet(text.clone()).is_text_selection_enabled(true);
            let both = StackPanel::new().spacing(4.0).children((strong(look.t(name)), text));
            parts.push(KeyedView::new(name, both));
        }
    }
    Expander::new()
        .header(look.t("Todo lo que pide"))
        .content(StackPanel::new().spacing(14.0).keyed_children(parts))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .into()
}

fn settings(look: &Look, game: &Card) -> Option<View> {
    if STORE {
        return None;
    }
    game.game.as_ref()?;
    let exe = look.state.games().exe(&game.id)?;
    let rows = SETTINGS.map(|setting| {
        let id = setting_id(setting, exe);
        let row = look.state.row(&id);
        let [name, what] = setting_words(setting).map(|text| look.t(text));
        let mut texts =
            vec![KeyedView::new("name", strong(name.clone())), KeyedView::new("what", quiet(what))];
        if setting == Setting::Priority {
            let program = exe.file_name().unwrap_or_default().to_string_lossy();
            let more =
                look.state.with("Vale para cualquier programa que se llame {0}.", &[&program]);
            texts.push(KeyedView::new("more", quiet(more)));
        }
        texts.extend(problem(look, row));
        let texts = StackPanel::new()
            .spacing(1.0)
            .vertical_alignment(VerticalAlignment::Center)
            .keyed_children(texts);
        let grid = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, switch(look, &id, name, row).grid_column(1)));
        KeyedView::new(id, card(grid).min_height(64.0))
    });
    let title = strong(look.t("Ajustes de este juego"))
        .automation_heading_level(AutomationHeadingLevel::Level2);
    let rows = StackPanel::new().spacing(5.0).keyed_children(rows);
    Some(StackPanel::new().spacing(8.0).children((title, rows)).into())
}
