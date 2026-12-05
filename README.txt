
BLOCKBUSTER (Rust + Slint) — A Single Lightweight .exe Without Python, Browser, or Qt

This is a Rust port of the utility featuring a Slint-based UI (dark theme) and the exact same core engine as the Python version.
It generates the same output: index.html, log.txt, and a hidden .catalog_cache folder on the selected drive.
BUILD (One-time setup on Windows)
1. Install Rust: https://rustup.rs (x86_64-pc-windows-msvc toolchain) and Visual Studio Build Tools ("Desktop development with C++" workload).
2. Run build.bat → this creates the Blockbuster_portable folder containing Blockbuster.exe.
Alternatively, build manually: cargo build --release → target\release\Blockbuster.exe.
3. Core engine tests (optional): test.bat (cargo test).
OPTIONAL FILES NEXT TO Blockbuster.exe
Popcorn.json          — Custom header animation (falls back to the built-in animation if omitted).
ffprobe.exe, ffmpeg.exe (can be placed in ffmpeg\ or bin\ subfolders) — Extracts audio tracks, subtitles, and cover art from MKV files.
catalog_config.json   — API keys and settings; generated via the UI ("Keys & Settings → Save"). Fully compatible with the Python version (you can simply copy your old config file).
libraries.json        — List of scanned drives (used for the "Play" buttons in HTML); generated automatically.
PASTING API KEYS
Ctrl+V works when using the English keyboard layout. For any layout, use the "Paste" button to the right of the input field.
HTML ACTION BUTTONS ("Play", "Show on disk")
The catalogopen:// protocol is registered automatically on the first scan (under HKCU, no admin rights required).
Manual commands: Blockbuster.exe --register [drive_letter] / Blockbuster.exe --unregister.
If you move the .exe to a different folder, re-scan a drive or run --register again.
LIMITATIONS
GUI mode only (no console UI). The --open, --register, and --unregister flags run silently without opening a window.
Closing the window during a scan safely stops the process and saves all progress to the cache.
FEATURES & CHANGELOG SUMMARY
Interface & Scanning
• "?" button in the top right corner: displays description, links (TMDB, OMDb, IMDb datasets, ffprobe, GitHub).
• Interface language: English / Ukrainian / Russian (defaults to English on first launch, then remembers your choice).
• UI theme: light / dark, saved in catalog_config.json (ui_language, ui_theme).
• The selected UI language automatically sets the language of the generated index.html catalog (UI elements, descriptions, genres, titles, and posters fetched from TMDB, falling back to original/English or embedded MKV covers). Caches are stored separately per language.
• Scanner logs in the UI window and log.txt are translated into the selected interface language. A full log of the most recent scan is saved to scan_log.txt next to Blockbuster.exe.
• "Auto-scroll log" checkbox in the bottom right corner beneath the log window.
• Long text in input fields (such as excluded folder lists) no longer stretches or breaks the window layout.
• Process appears simply as "Blockbuster" in Task Manager; browser tabs are titled "Blockbuster" across all languages with an embedded favicon.
Metadata & File Parsing
• Smarter TMDB matching: searches both with and without the release year, prioritizing exact title matches, year proximity, and vote counts.
• Release tags (HDDVDRip, HDTV, UHD, Remux, etc.) are stripped so they do not pollute movie titles.
• Filename year takes priority over folder year (e.g., The.Thing.1982 and The.Thing.2011 inside a The Thing (1982-2011) folder are recognized as distinct movies).
• Single-file documentaries are no longer misidentified as TV series with the same name if the release year doesn't match.
• Matroska tags inside MKV files (MOVIE/TITLE, DATE_RELEASED, IMDB, SUMMARY, GENRE, DIRECTOR, ACTOR, LAW_RATING) are read via ffprobe as a last-resort fallback to fill empty fields when .nfo files and online lookups yield nothing (or in offline mode).
• Expanded TMDB crew roles: includes Producers, Casting, Music Composer, Editor, Director of Photography, Screenplay/Writer, Costume Designer, Executive/Associate Producers, and "Based on" / "Story by" credits (up to two names per role).
Catalog Page & Movie Details Design
• Apple TV-style full-screen movie page: poster on the left; title, genres, synopsis, year, runtime, ratings, and action buttons on the right.
• Navigation: top-left close button (×), top-right ← → arrows (plus keyboard arrow keys and touch swipe support) to cycle through the current list with a slide transition, and Esc to close.
• Live video preview header: plays two silent 10-second clips directly from the local video file (at the 25% and 50% marks; first episode for TV series) with smooth fade-in/fade-out transitions, gradually blurring the still frame over 20 seconds afterward. Falls back to a blurred poster if the browser cannot decode the file (e.g., HEVC without hardware acceleration) or if "Reduce Motion" is enabled in the OS.
• Embedded typography: Golos Text for UI, Sofia Sans Extra Condensed for titles and italic taglines, and Jura for metadata lines—all embedded directly into index.html for 100% offline portability.
• Classic movie-poster billing block: credits (Studio presents · Director · Cast · Crew · Country · Age rating) are centered in Movie Letters Cyrillic with tight spacing and normalized diacritics, paired with monochrome IMDb, TMDB, and Rotten Tomatoes icon links.
• Vector codec & subtitle badges: Dolby (Digital, Digital Plus, Atmos, TrueHD), DTS / DTS-HD / DTS:X, FLAC, Opus, AAC, and [CC] subtitle format badges (SRT, ASS, PGS) are rendered using embedded SVG and subset fonts (~55 KB) that automatically adapt to light and dark themes.
• Action buttons (PLAY, IN BROWSER, SHOW ON DISK) feature a dark transparent bordered design with a multi-color CSS hover glow effect.
• Compact light/dark theme switcher located in the bottom right corner of the catalog page (saved in browser storage).
