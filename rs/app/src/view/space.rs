//! What takes the space: the large files, the ones that are twice, and the disk as blocks.

use std::path::Path;

use optieleven_app::blocks::{Block, blocks};
use optieleven_app::palette::{color, deep};
use optieleven_app::space::{CleanTab, Entry, Piece, Progress, Space, SpaceMessage, Where};
use optieleven_app::state::Message;
use optieleven_core::disk::Drive;
use optieleven_core::disk::kinds::Kind;
use optieleven_core::disk::same::Found;
use optieleven_core::size::count;
use windows_reactor::*;

use super::clean::written;
use super::shell::Event;
use super::{Look, big, card, quiet, strong};

const FOLDER: &str = "\u{E8B7}";
const FILE: &str = "\u{E8A5}";
const SHOW: &str = "\u{E838}";
const DELETE: &str = "\u{E74D}";

pub fn parts(look: &Look, tab: CleanTab) -> Vec<KeyedView> {
    let space = look.state.space();
    let mut parts = vec![KeyedView::new("places", places(look, space))];
    if let Some(going) = space.going() {
        parts.push(KeyedView::new("going", looking(look, going)));
        return parts;
    }
    let Some(tree) = space.tree() else {
        let text = look.t("Elige dónde mirar. Solo se mira: nada se borra sin que lo digas.");
        parts.push(KeyedView::new("none", quiet(text)));
        return parts;
    };
    match tab {
        CleanTab::Junk => {}
        CleanTab::Large => {
            parts.push(KeyedView::new("chosen", chosen(look, space, None)));
            let rows = |files: &[Found]| {
                let rows = files.iter();
                list(rows.map(|file| KeyedView::new(key(&file.path), one(look, file, false))))
            };
            if !space.old().is_empty() {
                let head = strong(look.t("Descargas olvidadas"))
                    .automation_heading_level(AutomationHeadingLevel::Level2);
                let more =
                    quiet(look.t("Llevan más de tres meses en Descargas sin que nadie las toque."));
                let head = StackPanel::new().spacing(1.0).children((head, more));
                let old = StackPanel::new().spacing(8.0).children((head, rows(space.old())));
                parts.push(KeyedView::new("old", old));
                let head = strong(look.t("Los más grandes"))
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .margin(Thickness::new(0.0, 6.0, 0.0, 0.0));
                parts.push(KeyedView::new("largest", head));
            }
            parts.push(KeyedView::new("large", rows(space.large())));
        }
        CleanTab::Same => match space.groups() {
            None => parts.push(KeyedView::new("reading", reading(look, space))),
            Some(groups) => {
                parts.push(KeyedView::new("chosen", chosen(look, space, Some(groups.len()))));
                let groups = groups.iter().map(|group| {
                    let rows = group.iter().enumerate();
                    let rows = rows.map(|(place, file)| {
                        KeyedView::new(key(&file.path), one(look, file, place == 0))
                    });
                    KeyedView::new(key(&group[0].path), list(rows))
                });
                parts.push(KeyedView::new(
                    "same",
                    StackPanel::new().spacing(16.0).keyed_children(groups),
                ));
            }
        },
        CleanTab::Disk => {
            let pieces = space.pieces();
            parts.push(KeyedView::new("way", way(look, space)));
            parts.push(KeyedView::new("blocks", map(look, &pieces)));
            let here = space.way().last().map_or(0, |(id, _)| *id);
            let bytes = tree.folders[here as usize].bytes;
            let rows = pieces.iter().enumerate().map(|(index, piece)| {
                KeyedView::new(format!("{index} {}", piece.name), line(look, piece, index, bytes))
            });
            parts.push(KeyedView::new(format!("in {here}"), list(rows)));
            parts.push(KeyedView::new("kinds", kinds(look, &tree.kinds)));
            if tree.hidden {
                let text = look.t("Windows no deja mirar algunas de sus carpetas.");
                parts.push(KeyedView::new("hidden", quiet(text)));
            }
        }
    }
    parts
}

fn does(look: &Look, message: SpaceMessage) -> Callback<()> {
    look.does(Message::Space(message))
}

fn key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn list(rows: impl IntoIterator<Item = KeyedView>) -> StackPanel {
    StackPanel::new()
        .spacing(5.0)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(rows)
}

fn tone(index: usize) -> Color {
    let (r, g, b) = color(index);
    Color::rgb(r, g, b)
}

/// The person's folders, and each disk with how full it is.
fn places(look: &Look, space: &Space) -> View {
    let mut all = vec![(Where::Person, look.t("Mis carpetas"), None)];
    for drive in space.drives() {
        let name = drive.path.to_string_lossy().trim_end_matches('\\').to_string();
        all.push((
            Where::Drive(drive.path.clone()),
            look.state.with("Disco {0}", &[&name]),
            Some(drive),
        ));
    }
    let across = if look.room >= 640.0 { 3 } else { 2 };
    let rows = all.len().div_ceil(across);
    let buttons = all.into_iter().enumerate().map(|(index, (place, name, drive))| {
        let is_here = space.place() == Some(&place);
        let button = Button::new()
            .on_click(does(look, SpaceMessage::Look(place)))
            .is_enabled(space.going().is_none() && !space.is_working())
            .automation_name(name.clone())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .padding(Thickness::new(14.0, 10.0, 14.0, 12.0))
            .content(place_of(look, name, drive));
        let edge = Border::new()
            .border_thickness(1.5)
            .corner_radius(6.0)
            .grid_column((index % across) as i32)
            .grid_row((index / across) as i32);
        let edge = if is_here { edge.border_brush(ThemeBrush::Accent) } else { edge };
        KeyedView::new(index, edge.content(button))
    });
    Grid::new()
        .columns(vec![GridLength::STAR; across])
        .rows(vec![GridLength::Auto; rows])
        .column_spacing(8.0)
        .row_spacing(8.0)
        .keyed_children(buttons)
        .into()
}

fn place_of(look: &Look, name: String, drive: Option<&Drive>) -> View {
    let (text, used) = match drive {
        Some(drive) => {
            let sizes = [drive.free, drive.size].map(|bytes| written(look, bytes));
            let text = look.state.with("{0} libres de {1}", &[&sizes[0], &sizes[1]]);
            (text, (drive.size - drive.free) as f64 / drive.size.max(1) as f64)
        }
        None => (look.t("Descargas, Documentos, Imágenes…"), 0.0),
    };
    let bar = ProgressBar::new()
        .maximum(1.0)
        .value(used)
        .opacity(if drive.is_some() { 1.0 } else { 0.0 })
        .margin(Thickness::new(0.0, 6.0, 0.0, 0.0));
    StackPanel::new().spacing(2.0).children((strong(name), quiet(text), bar)).into()
}

fn stop(look: &Look) -> View {
    Button::new()
        .on_click(does(look, SpaceMessage::Stop))
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .content(look.t("Parar"))
        .into()
}

fn working(look: &Look, number: u64, text: String, of: Option<u64>) -> View {
    let texts = StackPanel::new().children((big(written(look, number)), quiet(text)));
    let head = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(16.0)
        .children((texts, stop(look)));
    let bar = ProgressBar::new()
        .maximum(of.unwrap_or(1).max(1) as f64)
        .value(number as f64)
        .is_indeterminate(of.is_none())
        .automation_name(look.t("Mirando el disco"));
    card(StackPanel::new().spacing(14.0).children((head, bar)))
        .padding(Thickness::new(20.0, 14.0, 20.0, 18.0))
        .into()
}

fn looking(look: &Look, going: Progress) -> View {
    let files = count(going.files, look.state.words().language());
    working(look, going.bytes, look.state.with("vistos en {0} archivos", &[&files]), going.of)
}

fn reading(look: &Look, space: &Space) -> View {
    let text = look.t("leídos para comparar los que miden lo mismo");
    working(look, space.reading().unwrap_or(0), text, None)
}

/// What is chosen, and the button that sends it to the bin. `groups`: how many files are there more than once.
fn chosen(look: &Look, space: &Space, groups: Option<usize>) -> View {
    let picked = space.picked();
    let bytes: u64 = picked.iter().map(|thing| thing.bytes()).sum();
    let (number, text) = match groups {
        _ if !picked.is_empty() => (bytes, look.t("elegidos")),
        Some(0) => (0, look.t("No hay archivos repetidos.")),
        Some(_) => (space.copies(), look.t("ocupan las copias que sobran")),
        None if space.large().is_empty() => (0, look.t("No hay archivos grandes.")),
        None => {
            let all = space.large().iter().map(|file| file.bytes).sum();
            (all, look.t("ocupan los archivos más grandes"))
        }
    };
    let texts = StackPanel::new().children((big(written(look, number)), quiet(text)));
    let button = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("recycle")
        .is_enabled(!picked.is_empty() && !space.is_working())
        .on_click(does(look, SpaceMessage::Recycle))
        .content(look.t("Mover a la Papelera"));
    let mut buttons = Vec::new();
    if groups.is_some_and(|groups| groups > 0) {
        let all = Button::new()
            .is_enabled(!space.is_working())
            .on_click(does(look, SpaceMessage::PickCopies))
            .content(look.t("Elegir las copias"));
        buttons.push(KeyedView::new("all", all));
    }
    buttons.push(KeyedView::new("recycle", button));
    let buttons = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(buttons);
    let head: View = if look.narrow {
        StackPanel::new().spacing(12.0).children((texts, buttons)).into()
    } else {
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, buttons.grid_column(1)))
            .into()
    };
    card(head).padding(Thickness::new(20.0, 14.0, 20.0, 18.0)).into()
}

fn glyph(glyph: &str) -> FontIcon {
    FontIcon::new().glyph(glyph).font_size(16.0).vertical_alignment(VerticalAlignment::Center)
}

/// A button with only a drawing. Its name is what it does, and to what.
fn small(look: &Look, drawing: &str, does_what: &str, name: &str, message: SpaceMessage) -> View {
    let does_what = look.t(does_what);
    Button::new()
        .on_click(does(look, message))
        .is_enabled(!look.state.space().is_working())
        .automation_name(format!("{does_what}: {name}"))
        .vertical_alignment(VerticalAlignment::Center)
        .padding(Thickness::new(8.0, 6.0, 8.0, 6.0))
        .content(glyph(drawing))
        .tooltip(does_what)
}

fn problem(look: &Look, path: &Path) -> Option<KeyedView> {
    let why = look.state.space().problem(path)?;
    let line = TextBlock::new()
        .text(look.state.with("No se pudo: {0}", &[&look.t(why)]))
        .font_size(13.0)
        .foreground(ThemeBrush::SystemCritical)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(AutomationLiveSetting::Polite);
    Some(KeyedView::new("problem", line))
}

fn one(look: &Look, file: &Found, stays: bool) -> View {
    let space = look.state.space();
    let path = file.path.clone();
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let folder = path.parent().map(key).unwrap_or_default();
    let mut texts = vec![
        KeyedView::new("name", strong(name.clone())),
        KeyedView::new("folder", quiet(folder).text_trimming(TextTrimming::CharacterEllipsis)),
    ];
    if stays {
        let text = TextBlock::new()
            .text(look.t("Esta se queda"))
            .font_size(13.0)
            .foreground(ThemeBrush::AccentText);
        texts.push(KeyedView::new("stays", text));
    }
    texts.extend(problem(look, &path));
    let texts = StackPanel::new()
        .spacing(1.0)
        .margin(Thickness::new(6.0, 0.0, 0.0, 0.0))
        .keyed_children(texts);
    let first: View = if stays {
        texts.margin(Thickness::new(34.0, 0.0, 0.0, 0.0)).into()
    } else {
        let picked = path.clone();
        CheckBox::new()
            .is_checked(space.is_picked(&path))
            .is_enabled(!space.is_working())
            .automation_name(name.clone())
            .on_is_checked_changed(look.context.callback(move |on: Option<bool>| {
                let on = on == Some(true);
                Event::State(Message::Space(SpaceMessage::Pick(picked.clone(), on)))
            }))
            .content(texts)
            .into()
    };
    let size =
        if space.is_leaving(&path) { look.t("Moviendo…") } else { written(look, file.bytes) };
    let size = TextBlock::new().text(size).font_size(14.0);
    let end = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(12.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .children((
            size.vertical_alignment(VerticalAlignment::Center),
            small(look, SHOW, "Ver en su carpeta", &name, SpaceMessage::Show(path)),
        ));
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((first, end)),
    )
    .into()
}

/// The last part of a path. The top one, when it is only a group, is the person's folders.
fn short(look: &Look, name: &str) -> String {
    if name.is_empty() {
        return look.t("Mis carpetas");
    }
    let end = name.trim_end_matches('\\');
    end.rsplit('\\').next().unwrap_or(end).to_string()
}

fn way(look: &Look, space: &Space) -> View {
    let way = space.way();
    let last = way.len().saturating_sub(1);
    // a drive is seen from inside, not from the group that has it
    let skip = way.first().is_some_and(|(_, name)| name.is_empty())
        && matches!(space.place(), Some(Where::Drive(_)));
    let mut parts = Vec::new();
    for (index, (id, name)) in way.iter().enumerate().skip(usize::from(skip)) {
        let name = short(look, name);
        if index == last {
            let here = strong(name).font_size(18.0).text_wrapping(TextWrapping::NoWrap);
            let here = here.vertical_alignment(VerticalAlignment::Center);
            parts.push(KeyedView::new(*id, here));
        } else {
            let button =
                HyperlinkButton::new().on_click(does(look, SpaceMessage::Enter(*id))).content(name);
            parts.push(KeyedView::new(*id, button));
            parts.push(KeyedView::new(format!("after {id}"), glyph("\u{E76C}").font_size(10.0)));
        }
    }
    StackPanel::new().orientation(Orientation::Horizontal).spacing(4.0).keyed_children(parts).into()
}

const TALL: f64 = 300.0;

fn map(look: &Look, pieces: &[Piece]) -> View {
    let sizes: Vec<u64> = pieces.iter().map(|piece| piece.bytes).collect();
    match blocks(&sizes, look.room.max(200.0), TALL) {
        Some(block) => {
            Border::new().height(TALL).corner_radius(6.0).content(draw(look, pieces, &block)).into()
        }
        None => quiet(look.t("Aquí no hay nada.")).into(),
    }
}

fn draw(look: &Look, pieces: &[Piece], block: &Block) -> View {
    match block {
        Block::One { index, width, height } => {
            piece(look, &pieces[*index], *index, *width, *height)
        }
        Block::Two { across, first, parts } => {
            let [one, two] = &**parts;
            let (one, two) = (draw(look, pieces, one), draw(look, pieces, two));
            let lengths = [GridLength::Star(*first), GridLength::Star(1.0 - first)];
            let grid = Grid::new();
            if *across {
                let two = Border::new().grid_column(1).content(two);
                grid.columns(lengths).column_spacing(3.0).children((one, two)).into()
            } else {
                let two = Border::new().grid_row(1).content(two);
                grid.rows(lengths).row_spacing(3.0).children((one, two)).into()
            }
        }
    }
}

fn name_of(look: &Look, piece: &Piece) -> String {
    match &piece.entry {
        Entry::Rest { count: files, .. } => {
            let files = count(*files, look.state.words().language());
            look.state.with("y {0} archivos más", &[&files])
        }
        _ => short(look, &piece.name),
    }
}

/// The colour of a block, and of its line: the ones that are not told apart are grey.
fn place(piece: &Piece, index: usize) -> usize {
    const GREY: usize = 11;
    if matches!(piece.entry, Entry::Rest { .. }) { GREY } else { index % GREY }
}

fn piece(look: &Look, piece: &Piece, index: usize, width: f64, height: f64) -> View {
    let (r, g, b) = deep(place(piece, index));
    let more = |by: f64| {
        let part = |part: u8| (f64::from(part) * by).min(255.0) as u8;
        Color::rgb(part(r), part(g), part(b))
    };
    let name = name_of(look, piece);
    let size = written(look, piece.bytes);
    let white = Color::rgb(255, 255, 255);
    let line = |text: &str, large: f64| {
        TextBlock::new()
            .text(text)
            .font_size(large)
            .foreground(white)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .text_wrapping(TextWrapping::NoWrap)
    };
    let mut texts = Vec::new();
    if width > 64.0 && height > 30.0 {
        let title = line(&name, 13.0).font_weight(FontWeight::SEMI_BOLD);
        texts.push(KeyedView::new("name", title));
        if height > 48.0 {
            texts.push(KeyedView::new("size", line(&size, 12.0)));
        }
    }
    let texts = StackPanel::new()
        .vertical_alignment(VerticalAlignment::Top)
        .margin(Thickness::new(9.0, 6.0, 9.0, 6.0))
        .keyed_children(texts);
    let hint = format!("{name}: {size}");
    let Entry::Folder(id) = piece.entry else {
        return Border::new().background(more(1.0)).content(texts).tooltip(hint);
    };
    let clear = Color::argb(0, 0, 0, 0);
    let colors = [
        ("ButtonBackground", more(1.0)),
        ("ButtonBackgroundPointerOver", more(1.18)),
        ("ButtonBackgroundPressed", more(0.85)),
        ("ButtonBorderBrush", clear),
        ("ButtonBorderBrushPointerOver", clear),
        ("ButtonBorderBrushPressed", clear),
    ];
    let colors =
        colors.into_iter().fold(ResourceOverrides::new(), |all, (name, c)| all.set(name, c));
    Button::new()
        .resource_overrides(colors)
        .on_click(does(look, SpaceMessage::Enter(id)))
        .automation_name(hint.clone())
        .padding(Thickness::new(0.0, 0.0, 0.0, 0.0))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .vertical_content_alignment(VerticalAlignment::Stretch)
        .content(texts)
        .tooltip(hint)
}

fn line(look: &Look, piece: &Piece, index: usize, of: u64) -> View {
    let space = look.state.space();
    let thing = space.thing(piece);
    let name = name_of(look, piece);
    let is_folder = matches!(piece.entry, Entry::Folder(_));
    let drawing = glyph(if is_folder { FOLDER } else { FILE });
    let drawing = drawing.foreground(tone(place(piece, index)));
    let mut texts: Vec<KeyedView> = Vec::new();
    match piece.entry {
        Entry::Folder(id) => {
            let button = HyperlinkButton::new()
                .on_click(does(look, SpaceMessage::Enter(id)))
                .margin(Thickness::new(-12.0, -5.0, 0.0, -5.0))
                .content(name.clone());
            texts.push(KeyedView::new("name", button));
        }
        _ => texts.push(KeyedView::new("name", strong(name.clone()))),
    }
    let part = piece.bytes as f64 / of.max(1) as f64;
    let bar = Border::new().corner_radius(2.0).background(tone(place(piece, index)));
    let bar = Grid::new()
        .columns([GridLength::Star(part.max(0.003)), GridLength::Star((1.0 - part).max(0.0))])
        .height(4.0)
        .margin(Thickness::new(0.0, 4.0, 0.0, 0.0))
        .children((bar,));
    texts.push(KeyedView::new("bar", bar));
    texts.extend(thing.as_ref().and_then(|thing| problem(look, thing.path())));
    let texts = StackPanel::new()
        .spacing(1.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);

    let is_leaving = thing.as_ref().is_some_and(|thing| space.is_leaving(thing.path()));
    let size = if is_leaving { look.t("Moviendo…") } else { written(look, piece.bytes) };
    let size = TextBlock::new().text(size).font_size(14.0);
    let mut end = vec![KeyedView::new("size", size.vertical_alignment(VerticalAlignment::Center))];
    if let Some(thing) = thing {
        let show = SpaceMessage::Show(thing.path().to_path_buf());
        end.push(KeyedView::new("show", small(look, SHOW, "Ver en su carpeta", &name, show)));
        if piece.can_go {
            let go = SpaceMessage::RecycleOne(thing);
            let go = small(look, DELETE, "Mover a la Papelera", &name, go);
            end.push(KeyedView::new("go", go));
        }
    }
    let end = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .grid_column(2)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(end);
    card(
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(14.0)
            .children((drawing, texts, end)),
    )
    .into()
}

/// Of the whole look, not only of the folder that is open.
fn kinds(look: &Look, kinds: &[u64]) -> View {
    let mut all: Vec<_> = Kind::ALL.into_iter().zip(kinds.iter().copied()).collect();
    all.retain(|(_, bytes)| *bytes > 0);
    all.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    let across = if look.room >= 640.0 { 4 } else { 2 };
    let rows = all.len().div_ceil(across);
    let views = all.into_iter().enumerate().map(|(index, (kind, bytes))| {
        let texts = StackPanel::new()
            .margin(Thickness::new(0.0, 0.0, 0.0, 10.0))
            .grid_column((index % across) as i32)
            .grid_row((index / across) as i32)
            .children((strong(written(look, bytes)), quiet(look.t(kind.name()))));
        KeyedView::new(kind.name(), texts)
    });
    let grid = Grid::new()
        .columns(vec![GridLength::STAR; across])
        .rows(vec![GridLength::Auto; rows])
        .column_spacing(12.0)
        .keyed_children(views);
    let title = strong(look.t("Qué clase de archivos son"));
    let title = title.automation_heading_level(AutomationHeadingLevel::Level2);
    card(StackPanel::new().spacing(10.0).children((title, grid))).into()
}
