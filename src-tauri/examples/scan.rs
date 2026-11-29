//! cargo run -p nasuaframe --example scan -- <shot.png | --screen SECONDS | --watch> [--lang pt-BR] [--save out.png] [--items names.txt] [--full]
//! names.txt has one item per line, `name` or `name;english name`, used instead of the app catalog

#[cfg(windows)]
use nasua_core::model::Item;
#[cfg(windows)]
use nasua_core::reward::Catalog;

#[cfg(windows)]
struct Opts {
    lang: Option<String>,
    full: bool,
    save: Option<String>,
}

#[cfg(windows)]
type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[cfg(windows)]
fn main() -> Res<()> {
    use std::time::Duration;

    let mut args = std::env::args().skip(1);
    let (mut file, mut screen, mut watch, mut list) = (None, None, false, None);
    let mut opts = Opts {
        lang: None,
        full: false,
        save: None,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screen" => screen = Some(args.next().ok_or("--screen needs seconds")?.parse()?),
            "--watch" => watch = true,
            "--lang" => opts.lang = Some(args.next().ok_or("--lang needs a tag")?),
            "--full" => opts.full = true,
            "--save" => opts.save = Some(args.next().ok_or("--save needs a path")?),
            "--items" => list = Some(args.next().ok_or("--items needs a path")?),
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}").into()),
            _ => file = Some(arg),
        }
    }

    println!(
        "ocr languages: {:?}",
        nasuaframe_lib::scan::ocr::languages()?
    );
    let items = load_items(list)?;
    if items.is_empty() {
        println!("no catalog yet, open the app once or pass --items");
        return Ok(());
    }

    let catalog = Catalog::new(items);
    if watch {
        return watch_log(&opts, &catalog);
    }
    let from_screen = file.is_none();
    let img = match (file, screen) {
        (Some(path), _) => image::open(path)?.to_rgba8(),
        (None, Some(secs)) => {
            println!("capturing in {secs}s");
            std::thread::sleep(Duration::from_secs(secs));
            nasuaframe_lib::scan::capture_primary()?
        }
        _ => return Err("pass a png, --screen SECONDS or --watch".into()),
    };
    scan(&img, &opts, &catalog, None)?;
    if from_screen {
        save_shot(&img)?;
    }
    Ok(())
}

#[cfg(windows)]
fn load_items(list: Option<String>) -> Res<Vec<Item>> {
    use nasua_core::reward;
    use nasuaframe_lib::storage;

    let items: Vec<Item> = match list {
        Some(path) => std::fs::read_to_string(path)?
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let (name, name_en) = l.split_once(';').unwrap_or((l, l));
                Item {
                    id: name_en.trim().to_string(),
                    slug: name_en.trim().to_lowercase().replace(' ', "_"),
                    name: name.trim().to_string(),
                    name_en: name_en.trim().to_string(),
                    max_rank: None,
                    subtypes: Vec::new(),
                    ducats: None,
                    game_ref: String::new(),
                }
            })
            .collect(),
        None => {
            let db = std::path::PathBuf::from(std::env::var("APPDATA")?)
                .join("io.github.gguedesa.nasuaframe")
                .join("nasuaframe.db");
            storage::items::load_all(&storage::open(&db)?)?
                .into_iter()
                .filter(reward::is_relic_reward)
                .collect()
        }
    };
    Ok(items)
}

#[cfg(windows)]
fn save_shot(shot: &image::RgbaImage) -> Res<()> {
    let name = format!(
        "shot-{}.png",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs()
    );
    shot.save(&name)?;
    println!("saved {name}");
    Ok(())
}

#[cfg(windows)]
fn watch_log(opts: &Opts, catalog: &Catalog) -> Res<()> {
    use nasua_core::reward::{self, LogEvent};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    println!("listening to the game");
    let mut own = None;
    for line in nasuaframe_lib::relic::game_lines(Arc::new(AtomicBool::new(false))) {
        match reward::log_event(&line) {
            Some(LogEvent::OwnReward(game_ref)) => own = Some(game_ref),
            Some(LogEvent::GotRewards) => {
                std::thread::sleep(Duration::from_millis(650));
                let result = nasuaframe_lib::scan::capture_primary()
                    .map_err(Into::into)
                    .and_then(|img| {
                        scan(&img, opts, catalog, own.as_deref())?;
                        save_shot(&img)
                    });
                if let Err(e) = result {
                    eprintln!("scan failed: {e}");
                }
                own = None;
            }
            Some(LogEvent::Closed) => println!("reward screen closed\n"),
            None => {}
        }
    }
    Err("game debug output stopped".into())
}

#[cfg(windows)]
fn scan(img: &image::RgbaImage, opts: &Opts, catalog: &Catalog, own: Option<&str>) -> Res<()> {
    use nasua_core::reward;
    use nasuaframe_lib::scan;
    use std::time::Instant;

    let img = if opts.full {
        img.clone()
    } else {
        scan::names_strip(img)
    };
    let started = Instant::now();
    let (words, prepared) = scan::read_names(&img, opts.lang.as_deref())?;
    if let Some(path) = &opts.save {
        prepared.save(path)?;
    }
    println!(
        "ocr: {} words in {} ms",
        words.len(),
        started.elapsed().as_millis()
    );

    let mut line = usize::MAX;
    for word in &words {
        if word.line != line {
            line = word.line;
            print!("\n  ");
        }
        print!("{} ", word.text);
    }
    println!("\n");

    let mut own = own;
    let width = prepared.width() as f32;
    let card_width = if opts.full {
        scan::CARD_WIDTH * prepared.height() as f32
    } else {
        width / 4.0
    };
    for (_, card) in reward::cards(&words, width, card_width) {
        let Some((item, score)) = catalog.best_match(&card) else {
            continue;
        };
        let found = score >= reward::MIN_SCORE;
        let mine = found && own == Some(item.game_ref.as_str());
        if mine {
            own = None;
        }
        let mark = match (mine, found) {
            (true, _) => "me",
            (_, true) => "ok",
            _ => "--",
        };
        println!(
            "{mark} {score:.2}  {card:?} -> {} ({})",
            item.name, item.name_en
        );
        if found {
            show_price(item);
        } else {
            println!("          untradable or not read");
        }
    }

    if let Some(game_ref) = own {
        match catalog.items().iter().find(|i| i.game_ref == game_ref) {
            Some(item) => {
                println!("me  not read -> {} ({})", item.name, item.name_en);
                show_price(item);
            }
            None => println!("me  untradable -> {game_ref}"),
        }
    }
    Ok(())
}

#[cfg(windows)]
fn show_price(item: &Item) {
    use nasua_core::model::Platform;
    use nasua_core::reward;
    use nasua_market::rest;

    let price = match rest::fetch_top_orders(&item.slug, Platform::Pc, true, None, None) {
        Ok(orders) => reward::lowest_sell(&orders)
            .map_or("no sellers online".to_string(), |p| format!("{p}p")),
        Err(e) => format!("price failed: {e}"),
    };
    let ducats = item.ducats.map_or("-".to_string(), |d| d.to_string());
    println!("          {price}, {ducats} ducats");
    std::thread::sleep(std::time::Duration::from_millis(400));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("windows only for now");
}
