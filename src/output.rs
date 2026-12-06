//! Результат работы: постеры, рейтинги IMDb из датасета, логотипы, log.txt, index.html, права и скрытая папка кэша.
use crate::ctx::Ctx;
use crate::jv::{has, put, text_of, Obj};
use crate::titles::CATEGORY_LABELS;
use crate::util::*;
use base64::Engine;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const POSTER_MAX_W: u32 = 400;
const POSTER_QUALITY: u8 = 80;
const RATINGS_URL: &str = "https://datasets.imdbws.com/title.ratings.tsv.gz";
const POPCORN_BUILTIN: &str = include_str!("../assets/Popcorn.json");
const TEMPLATE: &str = include_str!("../assets/template.html");
const BUILTIN_SVG: [(&str, &str); 15] = [
    ("dts", include_str!("../assets/svg/dts.svg")),
    ("dtshd", include_str!("../assets/svg/dtshd.svg")),
    ("dtsx", include_str!("../assets/svg/dtsx.svg")),
    ("dtsx_w", include_str!("../assets/svg/dtsx_w.svg")),
    ("mp3", include_str!("../assets/svg/mp3.svg")),
    ("imdb", include_str!("../assets/svg/imdb.svg")),
    ("tmdb", include_str!("../assets/svg/tmdb.svg")),
    ("rt", include_str!("../assets/svg/rt.svg")),
    ("hevc", include_str!("../assets/svg/hevc.svg")),
    ("h264", include_str!("../assets/svg/h264.svg")),
    ("hdr10p", include_str!("../assets/svg/hdr10p.svg")),
    ("hdr10", include_str!("../assets/svg/hdr10.svg")),
    ("opus", include_str!("../assets/svg/opus.svg")),
    ("vorbis", include_str!("../assets/svg/vorbis.svg")),
    ("dv", include_str!("../assets/svg/dv.svg")),
];
const FONTS: [(&str, &[u8]); 9] = [
    ("bbGolos", include_bytes!("../assets/fonts/golos.woff")),
    ("bbSofia", include_bytes!("../assets/fonts/sofia.woff")),
    ("bbSofiaI", include_bytes!("../assets/fonts/sofiai.woff")),
    ("bbJura", include_bytes!("../assets/fonts/jura.woff")),
    ("bbMovie", include_bytes!("../assets/fonts/movie.woff")),
    ("bbPlay", include_bytes!("../assets/fonts/play.woff")),
    ("bbNunito", include_bytes!("../assets/fonts/nunito.woff")),
    ("bbArsenal", include_bytes!("../assets/fonts/arsenal.woff")),
    ("bbMichroma", include_bytes!("../assets/fonts/michroma.woff")),
];

/// @font-face для значков аудиокодеков (шрифты встраиваются в HTML).
fn fonts_css() -> String {
    FONTS
        .iter()
        .map(|(name, bytes)| {
            format!(
                "@font-face {{ font-family: {}; src: url(data:font/woff;base64,{}) format('woff'); font-weight: 1 1000; {} }}",
                name,
                b64(bytes),
                if *name == "bbSofiaI" { "font-style: italic;" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join("\n  ")
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn make_poster_uri(path: &Path) -> Result<String, String> {
    make_image_uri(path, POSTER_MAX_W, POSTER_QUALITY)
}

fn make_image_uri(path: &Path, max_w: u32, quality: u8) -> Result<String, String> {
    use image::codecs::jpeg::JpegEncoder;
    use image::imageops::FilterType;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    match image::load_from_memory(&bytes) {
        Ok(img) => {
            let img = if img.width() > max_w {
                let h = ((img.height() as u64) * (max_w as u64) / (img.width() as u64)) as u32;
                img.resize_exact(max_w, h.max(1), FilterType::Lanczos3)
            } else {
                img
            };
            let rgb = img.to_rgb8();
            let mut buf: Vec<u8> = Vec::new();
            {
                let mut enc = JpegEncoder::new_with_quality(&mut buf, quality);
                enc.encode_image(&rgb).map_err(|e| e.to_string())?;
            }
            Ok(format!("data:image/jpeg;base64,{}", b64(&buf)))
        }
        Err(_) => {
            // формат не распознан — встраиваем файл как есть
            let ext = ext_lower(&file_name(path));
            let mime = match ext.as_str() {
                ".png" => "png",
                ".webp" => "webp",
                _ => "jpeg",
            };
            Ok(format!("data:image/{};base64,{}", mime, b64(&bytes)))
        }
    }
}

/// Логотипы для HTML (встроенные SVG).
pub struct Logos {
    pub links: Obj,
    pub unknown: Vec<String>,
    pub copied: usize,
}

impl Ctx {
    pub fn poster_data_uri(&mut self, path: &Path) -> String {
        if let Some(u) = self.poster_cache.get(path) {
            return u.clone();
        }
        let uri = match make_poster_uri(path) {
            Ok(u) => u,
            Err(e) => {
                self.say(&format!("  ! не удалось прочитать постер {}: {}", path.display(), e));
                String::new()
            }
        };
        self.poster_cache.insert(path.to_path_buf(), uri.clone());
        uri
    }

    /// Кадр-фон: ширина до 780 px, JPEG q72.
    pub fn backdrop_data_uri(&mut self, path: &Path) -> String {
        match make_image_uri(path, 780, 72) {
            Ok(u) => u,
            Err(e) => {
                self.say(&format!("  ! не удалось прочитать кадр-фон {}: {}", path.display(), e));
                String::new()
            }
        }
    }

    // ───────────── рейтинг IMDb из официальных датасетов ─────────────
    fn imdb_ratings_file(&mut self) -> Option<PathBuf> {
        let path = self.cache_dir.join("title.ratings.tsv.gz");
        let fresh = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .map(|d| d.as_secs() < 24 * 3600)
            .unwrap_or(false);
        if fresh {
            return Some(path);
        }
        let _ = std::fs::create_dir_all(&self.cache_dir);
        self.say("  Загружаю рейтинги IMDb (datasets.imdbws.com)...");
        let tmp = self.cache_dir.join("title.ratings.tsv.gz.part");
        let res: Result<(), String> = (|| {
            let resp = self.agent.get(RATINGS_URL).timeout(Duration::from_secs(180)).call().map_err(|e| e.to_string())?;
            let mut rd = resp.into_reader();
            let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            std::io::copy(&mut rd, &mut f).map_err(|e| e.to_string())?;
            drop(f);
            std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
            Ok(())
        })();
        if let Err(e) = res {
            let tail = if path.is_file() { "; использую прошлую копию" } else { "" };
            self.say(&format!("  ! не удалось скачать датасет рейтингов IMDb: {}{}", e, tail));
        }
        if path.is_file() { Some(path) } else { None }
    }

    /// Подставляет актуальный рейтинг и число голосов IMDb по IMDb ID (кроме рейтингов, заданных в .nfo).
    pub fn apply_imdb_ratings(&mut self, items: &mut Vec<Value>) -> usize {
        let needs = |it: &Value| -> bool {
            let o = match it.as_object() { Some(o) => o, None => return false };
            has(o, "imdb") && (has(o, "rating_src") || !has(o, "rating"))
        };
        let mut ids: std::collections::HashSet<String> = std::collections::HashSet::new();
        for it in items.iter() {
            if needs(it) {
                ids.insert(it.get("imdb").map(text_of).unwrap_or_default());
            }
        }
        if ids.is_empty() {
            return 0;
        }
        let path = match self.imdb_ratings_file() {
            Some(p) => p,
            None => return 0,
        };
        let mut found: HashMap<String, (String, String)> = HashMap::new();
        let file = match std::fs::File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                self.say(&format!("  ! не удалось прочитать датасет рейтингов IMDb: {}", e));
                return 0;
            }
        };
        let rd = BufReader::new(flate2::read::GzDecoder::new(file));
        let mut first = true;
        for line in rd.lines() {
            let line = match line {
                Ok(l) => l,
                Err(e) => {
                    self.say(&format!("  ! не удалось прочитать датасет рейтингов IMDb: {}", e));
                    return 0;
                }
            };
            if first {
                first = false; // заголовок
                continue;
            }
            let mut it = line.splitn(2, '\t');
            let tc = it.next().unwrap_or("");
            let rest = it.next().unwrap_or("");
            if ids.contains(tc) {
                let mut p = rest.trim().splitn(2, '\t');
                let r = p.next().unwrap_or("").to_string();
                let v = p.next().unwrap_or("").to_string();
                found.insert(tc.to_string(), (r, v));
                if found.len() == ids.len() {
                    break;
                }
            }
        }
        let mut n = 0usize;
        for it in items.iter_mut() {
            let ok = needs(it);
            let imdb = it.get("imdb").map(text_of).unwrap_or_default();
            if let (true, Some(hit)) = (ok, found.get(&imdb)) {
                if let (Ok(r), Ok(v)) = (hit.0.parse::<f64>(), hit.1.parse::<i64>()) {
                    if let Some(o) = it.as_object_mut() {
                        put(o, "rating", format!("{:.1}", r));
                        put(o, "rating_src", "IMDb");
                        put(o, "votes", v);
                        n += 1;
                    }
                }
            }
        }
        let total = items.len();
        self.say(&format!("  Рейтинг IMDb из датасета: {} из {} карточек", n, total));
        n
    }

    /// Встроенные SVG-логотипы (DTS, DTS-HD, mp3, IMDb, TMDB, Rotten Tomatoes) → data-URI для вставки в HTML.
    pub fn sync_logos(&mut self, _root: &Path) -> Logos {
        let mut logos = Logos { links: Obj::new(), unknown: Vec::new(), copied: 0 };
        for (k, svg) in BUILTIN_SVG.iter() {
            put(&mut logos.links, k, format!("data:image/svg+xml;base64,{}", b64(svg.as_bytes())));
        }
        logos
    }

    /// Popcorn.json (Lottie): рядом с программой или встроенный; → компактный JSON для вставки в HTML.
    pub fn load_popcorn(&self) -> String {
        for base in [self.app_dir.clone(), self.app_dir.join("logos")] {
            let mut names = list_dir(&base);
            names.sort();
            for name in names {
                let l = name.to_lowercase();
                if l == "popcorn.json" || l == "logo.json" || l == "header.json" {
                    if let Some(s) = popcorn_from(&std::fs::read_to_string(base.join(&name)).unwrap_or_default()) {
                        return s;
                    }
                }
            }
        }
        popcorn_from(POPCORN_BUILTIN).unwrap_or_else(|| "null".to_string())
    }

    // ───────────── права на запись, скрытая папка ─────────────
    /// Проверяет доступ на запись к <диск>\.catalog_cache и к корню диска; при отказе пробует выдать права или уходит в запасную папку.
    pub fn prepare_output(&mut self, root: &Path) {
        self.out_dir = root.to_path_buf();
        self.cache_in_root = true;
        if can_write(&self.cache_dir) {
            return;
        }
        let cd = self.cache_dir.clone();
        self.say(&format!("  ! нет доступа на запись в {}", cd.display()));
        if cfg!(windows) && cd.is_dir() {
            // вернуть себе права на папку (если мы её владелец)
            let user = std::env::var("USERNAME").unwrap_or_default();
            let mut c1 = Command::new("icacls");
            c1.arg(&cd).args(["/grant", &format!("{}:(OI)(CI)F", user), "/T", "/C", "/Q"]);
            let _ = run_capture(c1, 120);
            let mut c2 = Command::new("attrib");
            c2.arg("-R").arg(&cd).args(["/S", "/D"]);
            let _ = run_capture(c2, 60);
            if can_write(&cd) {
                self.say("    права восстановлены");
                return;
            }
        }
        let base: PathBuf = match std::env::var_os("LOCALAPPDATA") {
            Some(p) => PathBuf::from(p),
            None => {
                let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
                home.join(".local").join("share")
            }
        };
        let rs = root.to_string_lossy().to_string();
        let tag_src = if rs.chars().nth(1) == Some(':') { rs.chars().take(2).collect::<String>() } else { file_name(root) };
        let mut tag: String = tag_src.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
        if tag.is_empty() {
            tag = "root".to_string();
        }
        let alt = base.join("Blockbuster").join("cache").join(&tag);
        self.cache_dir = alt.join(".catalog_cache");
        self.cache_in_root = false;
        self.say(&format!(
            "    кэш будет храниться здесь: {}\n    (чтобы вернуть кэш на диск: удалите папку {} от имени администратора или выдайте себе «Полный доступ» в Свойства → Безопасность)",
            self.cache_dir.display(),
            root.join(".catalog_cache").display()
        ));
        if !can_write(&self.cache_dir) {
            self.cache_dir = std::env::temp_dir().join("Blockbuster").join(&tag).join(".catalog_cache");
            let _ = std::fs::create_dir_all(&self.cache_dir);
        }
        if !can_write(root) {
            self.out_dir = base.join("Blockbuster").join("out").join(&tag);
            let _ = std::fs::create_dir_all(&self.out_dir);
            self.say(&format!(
                "  ! корень {} закрыт для записи — index.html и log.txt будут сохранены в {}",
                root.display(),
                self.out_dir.display()
            ));
        }
    }

    /// Windows: делает .catalog_cache скрытой папкой. Ссылки из HTML продолжают работать.
    pub fn hide_cache(&self) {
        if !cfg!(windows) || !self.cache_dir.is_dir() {
            return;
        }
        let mut c = Command::new("attrib");
        c.arg("+H").arg(&self.cache_dir);
        let _ = run_capture(c, 30);
    }

    // ───────────── log.txt ─────────────
    pub fn write_log(&self, root: &Path, items: &[Value], online_on: bool) {
        let line = |it: &Value| -> String {
            let p = unquote(&it.get("video").map(text_of).unwrap_or_default()).replace('/', "\\");
            let title = it.get("title").map(text_of).unwrap_or_default();
            let year = it.get("year").map(text_of).unwrap_or_default();
            let want = if !year.is_empty() { format!("{} ({})", title, year) } else { title };
            let mut s = format!("  {}\n      искали как: «{}»", p, want);
            if it.get("kind").and_then(|k| k.as_str()) == Some("show") {
                let n = it.get("episodes_count").map(text_of).filter(|s| !s.is_empty()).unwrap_or_else(|| "?".to_string());
                s.push_str(&format!("   [сериал, серий: {}]", n));
            }
            s
        };
        let flag = |it: &Value, k: &str| it.as_object().map(|o| has(o, k)).unwrap_or(false);
        let title_of = |it: &Value| it.get("title").map(text_of).unwrap_or_default().to_lowercase();
        let mut nf: Vec<&Value> = items.iter().filter(|it| !flag(it, "imdb") && !flag(it, "tmdb")).collect();
        let mut np: Vec<&Value> =
            items.iter().filter(|it| !flag(it, "poster") && (flag(it, "imdb") || flag(it, "tmdb"))).collect();
        nf.sort_by_key(|x| title_of(x));
        np.sort_by_key(|x| title_of(x));
        let mut out: Vec<String> = vec![
            format!("Каталог {} — {}", root.display(), chrono::Local::now().format("%Y-%m-%d %H:%M")),
            format!(
                "Карточек: {}; не найдено: {}; найдено, но без постера: {}; пропущено папок: {}",
                items.len(),
                nf.len(),
                np.len(),
                self.ignored.len()
            ),
            String::new(),
        ];
        if !online_on {
            out.push("! Онлайн-поиск был выключен (нет ключей или --offline): список «не найдено» неполон/недостоверен.".to_string());
            out.push(String::new());
        }
        out.push("=== НЕ НАЙДЕНО В ИНТЕРНЕТЕ (нет IMDb/TMDB ID) — переименуйте в «Название (Год)» ===".to_string());
        if nf.is_empty() {
            out.push("  (нет)".to_string());
        }
        for it in &nf {
            out.push(line(it));
        }
        out.push(String::new());
        out.push("=== НАЙДЕНО, НО БЕЗ ПОСТЕРА ===".to_string());
        if np.is_empty() {
            out.push("  (нет)".to_string());
        }
        for it in &np {
            out.push(line(it));
        }
        out.push(String::new());
        out.push("=== ПРОПУЩЕННЫЕ ПАПКИ (по имени) ===".to_string());
        let mut ign = self.ignored.clone();
        ign.sort();
        if ign.is_empty() {
            out.push("  (нет)".to_string());
        }
        for p in ign {
            out.push(format!("  {}", p));
        }
        let base = if self.out_dir.as_os_str().is_empty() { root.to_path_buf() } else { self.out_dir.clone() };
        let path = base.join("log.txt");
        // utf-8-sig: Блокнот Windows корректно покажет кириллицу
        let mut data: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
        let text = crate::logtr::translate(crate::i18n::lang_from_code(&self.html_lang), &(out.join("\n") + "\n"));
        data.extend(text.into_bytes());
        match std::fs::write(&path, data) {
            Ok(_) => self.say(&format!(
                "Лог не найденного: {}  (не найдено: {}, без постера: {})",
                path.display(),
                nf.len(),
                np.len()
            )),
            Err(e) => self.say(&format!("  ! не удалось записать log.txt: {}", e)),
        }
    }

    // ───────────── index.html ─────────────
    pub fn render_html(&self, root: &Path, items: &[Value], logos: &Obj) -> String {
        let esc = |s: String| s.replace("</", "<\\/");
        let cats: Vec<Value> = CATEGORY_LABELS
            .iter()
            .map(|(k, v)| {
                let mut o = Obj::new();
                put(&mut o, "id", *k);
                put(&mut o, "label", *v);
                Value::Object(o)
            })
            .collect();
        let payload = esc(serde_json::to_string(&Value::Array(items.to_vec())).unwrap_or_else(|_| "[]".to_string()));
        // данные для .bat, который страница предлагает скачать (регистрация кнопок «на диске»)
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bat = Obj::new();
        put(&mut bat, "python", exe);
        put(&mut bat, "script", "");
        let mut lib = Obj::new();
        put(&mut lib, "root", root.to_string_lossy().into_owned());
        let js = |v: Value| esc(serde_json::to_string(&v).unwrap_or_else(|_| "null".to_string()));
        let html_lang = self.html_lang.clone();
        TEMPLATE
            .replace("__FONTS_CSS__", &fonts_css())
            .replace("__LANG__", &html_lang)
            .replace("__CATEGORIES__", &serde_json::to_string(&Value::Array(cats)).unwrap_or_default())
            .replace("__BAT_INFO__", &js(Value::Object(bat)))
            .replace("__LIB__", &js(Value::Object(lib)))
            .replace("__LOGOS__", &serde_json::to_string(&Value::Object(logos.clone())).unwrap_or_else(|_| "{}".to_string()))
            .replace("__POPCORN__", &self.load_popcorn())
            .replace("__MOVIES_DATA__", &payload)
    }
}

fn popcorn_from(txt: &str) -> Option<String> {
    let v: Value = serde_json::from_str(txt.trim_start_matches('\u{feff}')).ok()?;
    let ok = v.get("layers").map(crate::jv::truthy).unwrap_or(false);
    if !ok {
        return None;
    }
    serde_json::to_string(&v).ok().map(|s| s.replace("</", "<\\/"))
}
