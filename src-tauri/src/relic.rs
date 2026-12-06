#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use nasua_core::model::Item;
use nasua_core::reward::{self, Catalog};
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RewardCard {
    pub slot: f32,
    pub name: String,
    pub found: bool,
    pub ducats: Option<u16>,
    pub platinum: Option<u32>,
    pub pricing: bool,
    #[serde(skip)]
    slug: String,
    #[serde(skip)]
    game_ref: String,
}

impl RewardCard {
    fn found(slot: f32, item: &Item) -> Self {
        RewardCard {
            slot,
            name: item.name.clone(),
            found: true,
            ducats: item.ducats,
            platinum: None,
            pricing: true,
            slug: item.slug.clone(),
            game_ref: item.game_ref.clone(),
        }
    }

    fn unread(slot: f32, text: String) -> Self {
        RewardCard {
            slot,
            name: text,
            found: false,
            ducats: None,
            platinum: None,
            pricing: false,
            slug: String::new(),
            game_ref: String::new(),
        }
    }
}

/// own reward not matched on screen takes the first unread card, ocr missed it or it's untradable.
/// with no card left it goes to the first free slot, the center for a solo run
fn build_cards(texts: Vec<(f32, String)>, catalog: &Catalog, own: Option<&str>) -> Vec<RewardCard> {
    let mut cards: Vec<RewardCard> = texts
        .into_iter()
        .map(|(slot, text)| match catalog.best_match(&text) {
            Some((item, score)) if score >= reward::MIN_SCORE => RewardCard::found(slot, item),
            best => {
                let (name, score) = best.map_or(("-", 0.0), |(i, s)| (i.name.as_str(), s));
                log::info!("relic card not matched: {text:?}, closest {name} {score:.2}");
                RewardCard::unread(slot, text)
            }
        })
        .collect();
    let Some(path) = own else {
        return cards;
    };
    let index = cards
        .iter()
        .position(|c| c.game_ref == path)
        .or_else(|| cards.iter().position(|c| !c.found))
        .unwrap_or_else(|| {
            let slots: &[f32] = if cards.iter().any(|c| c.slot.fract() != 0.0) {
                &[-1.5, -0.5, 0.5, 1.5]
            } else {
                &[0.0, -1.0, 1.0]
            };
            let slot = slots
                .iter()
                .copied()
                .find(|s| cards.iter().all(|c| c.slot != *s))
                .unwrap_or(0.0);
            let name = path.rsplit('/').next().unwrap_or(path);
            cards.push(RewardCard::unread(slot, name.into()));
            cards.len() - 1
        });
    let slot = cards[index].slot;
    if let Some(item) = catalog.items().iter().find(|i| i.game_ref == path) {
        cards[index] = RewardCard::found(slot, item);
    }
    cards
}

#[derive(Default)]
pub struct RelicWatch(Mutex<Option<Arc<AtomicBool>>>);

pub fn set(app: &AppHandle, on: bool) {
    let state = app.state::<RelicWatch>();
    let mut running = state.0.lock().unwrap();
    if on && running.is_none() {
        let stop = Arc::new(AtomicBool::new(false));
        *running = Some(stop.clone());
        let app = app.clone();
        std::thread::spawn(move || run(app, stop));
    } else if !on && let Some(stop) = running.take() {
        stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(not(windows))]
fn run(_app: AppHandle, _stop: Arc<AtomicBool>) {
    log::warn!("relic rewards only work on windows for now");
}

#[cfg(windows)]
const LABEL: &str = "rewards";

#[cfg(windows)]
fn run(app: AppHandle, stop: Arc<AtomicBool>) {
    use std::collections::HashMap;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::{Duration, Instant};

    use nasua_core::reward::LogEvent;

    if let Err(e) = window(&app) {
        log::warn!("relic rewards window failed: {e}");
        return;
    }
    let lines = game_lines(stop.clone());
    log::info!("relic rewards: listening to the game");

    let mut own = None;
    let mut prices = HashMap::new();
    let mut language: Option<GameLanguage> = None;
    let mut shown: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        let line = match lines.recv_timeout(Duration::from_millis(500)) {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(tag) = line.as_deref().and_then(reward::game_language) {
            match crate::catalog::refresh(&app.state::<crate::commands::Db>()) {
                Ok(outcome) => log::info!("catalog refresh on game launch: {outcome:?}"),
                Err(e) => log::warn!("catalog refresh on game launch failed: {e}"),
            }
            language = Some(GameLanguage::load(&app, tag));
        }
        if let Some(line) = line {
            match reward::log_event(&line) {
                Some(LogEvent::OwnReward(game_ref)) => own = Some(game_ref),
                Some(LogEvent::GotRewards) => {
                    if language.is_none() {
                        language = Some(GameLanguage::from_log(&app));
                    }
                    std::thread::sleep(Duration::from_millis(200));
                    if let Err(e) = scan(&app, own.take(), &mut prices, language.as_ref()) {
                        log::warn!("relic scan failed: {e}");
                    }
                    shown = Some(Instant::now());
                }
                Some(LogEvent::Closed) => {
                    hide(&app);
                    shown = None;
                }
                None => {}
            }
        }
        if shown.is_some_and(|at| at.elapsed() > Duration::from_secs(30)) {
            hide(&app);
            shown = None;
        }
    }
    hide(&app);
}

/// EE.log is written late, the debug output (DBWIN) comes as the game logs
#[cfg(windows)]
fn game_lines(stop: Arc<AtomicBool>) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Err(e) = read_debug_output(&tx, &stop) {
            log::warn!("game debug output failed: {e}");
        }
    });
    rx
}

/// the game waits for us on every line, so only copy it and hand it over
#[cfg(windows)]
fn read_debug_output(
    tx: &std::sync::mpsc::Sender<String>,
    stop: &AtomicBool,
) -> windows::core::Result<()> {
    use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
    use windows::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
    };
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
    use windows::core::{Error, w};

    const SIZE: usize = 4096;
    unsafe {
        let ready = CreateEventW(None, false, false, w!("DBWIN_BUFFER_READY"))?;
        let data = CreateEventW(None, false, false, w!("DBWIN_DATA_READY"))?;
        let mapping = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            None,
            PAGE_READWRITE,
            0,
            SIZE as u32,
            w!("DBWIN_BUFFER"),
        )?;
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, SIZE);
        let result = if view.Value.is_null() {
            Err(Error::from_thread())
        } else {
            let mut buffer = [0u8; SIZE - 4];
            let mut result = SetEvent(ready);
            while result.is_ok() && !stop.load(Ordering::Relaxed) {
                if WaitForSingleObject(data, 200) != WAIT_OBJECT_0 {
                    continue;
                }
                let pid = *(view.Value as *const u32);
                let text = (view.Value as *const u8).add(4);
                std::ptr::copy_nonoverlapping(text, buffer.as_mut_ptr(), buffer.len());
                result = SetEvent(ready);
                if !is_game(pid) {
                    continue;
                }
                let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
                if tx
                    .send(String::from_utf8_lossy(&buffer[..end]).into_owned())
                    .is_err()
                {
                    break;
                }
            }
            let _ = UnmapViewOfFile(view);
            result
        };
        let _ = CloseHandle(mapping);
        let _ = CloseHandle(data);
        let _ = CloseHandle(ready);
        result
    }
}

#[cfg(windows)]
fn is_game(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        read.is_ok()
            && String::from_utf16_lossy(&path[..len as usize])
                .to_lowercase()
                .ends_with("\\warframe.x64.exe")
    }
}

#[cfg(windows)]
#[derive(Default)]
struct GameLanguage {
    ocr: Option<String>,
    names: Vec<Item>,
}

#[cfg(windows)]
impl GameLanguage {
    fn load(app: &AppHandle, tag: &str) -> Self {
        use nasua_market::rest;

        use crate::commands::Db;
        use crate::storage::settings;

        let ocr = crate::scan::ocr::languages().ok().and_then(|installed| {
            installed
                .into_iter()
                .find(|l| l == tag || l.starts_with(&format!("{tag}-")))
        });
        if ocr.is_none() {
            log::info!("relic rewards: no windows ocr pack for the game language {tag}");
        }
        let app_language = settings::load(&app.state::<Db>().lock().unwrap())
            .map(|s| s.language)
            .unwrap_or_default();
        let names = if tag == "en" || tag == app_language || !rest::LANGUAGES.contains(&tag) {
            Vec::new()
        } else {
            match rest::fetch_items(tag) {
                Ok(items) => items.into_iter().filter(reward::is_relic_reward).collect(),
                Err(e) => {
                    log::warn!("relic rewards: {tag} names failed: {e}");
                    Vec::new()
                }
            }
        };
        log::info!("relic rewards: game in {tag}, {} extra names", names.len());
        GameLanguage { ocr, names }
    }

    fn from_log(app: &AppHandle) -> Self {
        use std::io::BufRead;

        let path = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default())
            .join("Warframe")
            .join("EE.log");
        let mut first = String::new();
        let _ = std::fs::File::open(path).map(|f| std::io::BufReader::new(f).read_line(&mut first));
        match reward::game_language(&first) {
            Some(tag) => Self::load(app, tag),
            None => Self::default(),
        }
    }
}

#[cfg(windows)]
type Prices = std::collections::HashMap<String, (Option<u32>, std::time::Instant)>;

#[cfg(windows)]
fn scan(
    app: &AppHandle,
    own: Option<String>,
    prices: &mut Prices,
    language: Option<&GameLanguage>,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::time::{Duration, Instant};

    use nasua_core::model::Platform;
    use nasua_market::rest;
    use tauri::Emitter;

    use crate::commands::Db;
    use crate::scan;
    use crate::storage::items;

    let started = Instant::now();
    let (shot, area) = scan::capture_game(is_game)?;
    let (words, prepared) = scan::read_names(
        &scan::names_strip(&shot),
        language.and_then(|l| l.ocr.as_deref()),
    )?;
    let mut catalog = Catalog::new(
        items::load_all(&app.state::<Db>().lock().unwrap())?
            .into_iter()
            .filter(reward::is_relic_reward)
            .collect(),
    );
    if let Some(language) = language {
        catalog.add_names(&language.names);
    }
    let width = prepared.width() as f32;
    let texts = reward::cards(&words, width, width / 4.0);
    let mut cards = build_cards(texts, &catalog, own.as_deref());
    log::info!(
        "relic scan: {} cards in {} ms",
        cards.len(),
        started.elapsed().as_millis()
    );
    if cards.is_empty() {
        return Ok(());
    }

    show(app, area, &cards)?;
    app.emit_to(LABEL, "relic-rewards", &cards)?;
    let mut last_call: Option<Instant> = None;
    for i in 0..cards.len() {
        if !cards[i].pricing {
            continue;
        }
        let slug = cards[i].slug.clone();
        cards[i].platinum = match prices.get(&slug) {
            Some((platinum, at)) if at.elapsed() < Duration::from_secs(600) => *platinum,
            _ => {
                if let Some(at) = last_call {
                    std::thread::sleep(Duration::from_millis(350).saturating_sub(at.elapsed()));
                }
                last_call = Some(Instant::now());
                match rest::fetch_top_orders(&slug, Platform::Pc, true, None, None) {
                    Ok(orders) => {
                        let platinum = reward::lowest_sell(&orders);
                        prices.insert(slug, (platinum, Instant::now()));
                        platinum
                    }
                    Err(e) => {
                        log::warn!("price for {slug} failed: {e}");
                        None
                    }
                }
            }
        };
        cards[i].pricing = false;
        app.emit_to(LABEL, "relic-rewards", &cards)?;
    }
    Ok(())
}

#[cfg(windows)]
fn window(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("rewards".into()))
        .title("NasuaFrame")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .transparent(true)
        .build()?;
    window.set_ignore_cursor_events(true)?;
    Ok(window)
}

#[cfg(windows)]
fn show(app: &AppHandle, game: crate::scan::Area, cards: &[RewardCard]) -> tauri::Result<()> {
    use tauri::{PhysicalPosition, PhysicalSize};

    let window = window(app)?;
    let height = game.height as f32;
    let card = crate::scan::CARD_WIDTH * height;
    let (first, last) = cards.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| {
        (lo.min(c.slot), hi.max(c.slot))
    });
    let width = card * (last - first + 1.0);
    window.set_size(PhysicalSize::new(width as u32, (0.09 * height) as u32))?;
    window.set_position(PhysicalPosition::new(
        game.x + (game.width as f32 / 2.0 + (first - 0.5) * card) as i32,
        game.y + (0.54 * height) as i32,
    ))?;
    window.show()
}

#[cfg(windows)]
fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, game_ref: &str) -> Item {
        Item {
            id: name.into(),
            slug: name.to_lowercase().replace(' ', "_"),
            name: name.into(),
            name_en: name.into(),
            max_rank: None,
            subtypes: Vec::new(),
            ducats: Some(15),
            game_ref: game_ref.into(),
        }
    }

    fn texts(names: &[&str]) -> Vec<(f32, String)> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (i as f32 - 0.5, n.to_string()))
            .collect()
    }

    fn summary(cards: &[RewardCard]) -> Vec<(&str, bool)> {
        cards.iter().map(|c| (c.name.as_str(), c.found)).collect()
    }

    #[test]
    fn own_reward_marks_its_card() {
        let items = [
            item("Braton Prime Barrel", "/b"),
            item("Fang Prime Blade", "/f"),
        ];
        let cards = build_cards(
            texts(&["Braton Prime Barrel", "Fang Prime Blade"]),
            &Catalog::new(items.to_vec()),
            Some("/f"),
        );
        assert_eq!(
            summary(&cards),
            [("Braton Prime Barrel", true), ("Fang Prime Blade", true)]
        );
    }

    #[test]
    fn own_reward_fills_the_card_ocr_missed() {
        let items = [
            item("Braton Prime Barrel", "/b"),
            item("Fang Prime Blade", "/f"),
        ];
        let cards = build_cards(
            texts(&["Braton Prime Barrel", "Fxng Pr1"]),
            &Catalog::new(items.to_vec()),
            Some("/f"),
        );
        assert_eq!(
            summary(&cards),
            [("Braton Prime Barrel", true), ("Fang Prime Blade", true)]
        );
        assert!(cards[1].pricing);
    }

    #[test]
    fn own_reward_nothing_read_goes_to_a_free_slot() {
        let items = [item("Fang Prime Blade", "/f")];
        let solo = build_cards(Vec::new(), &Catalog::new(items.to_vec()), Some("/f"));
        assert_eq!(solo[0].slot, 0.0);
        assert_eq!(summary(&solo), [("Fang Prime Blade", true)]);

        let items = [
            item("Braton Prime Barrel", "/b"),
            item("Fang Prime Blade", "/f"),
        ];
        let pair = build_cards(
            texts(&["Braton Prime Barrel"]),
            &Catalog::new(items.to_vec()),
            Some("/f"),
        );
        assert_eq!(pair[1].slot, -1.5);
    }

    #[test]
    fn untradable_own_reward_keeps_the_read_text() {
        let items = [item("Braton Prime Barrel", "/b")];
        let cards = build_cards(
            texts(&["Braton Prime Barrel", "Forma (Diagrama)"]),
            &Catalog::new(items.to_vec()),
            Some("/Lotus/Types/Recipes/Components/FormaBlueprint"),
        );
        assert_eq!(
            summary(&cards),
            [("Braton Prime Barrel", true), ("Forma (Diagrama)", false)]
        );
    }
}
