//! Every text the user sees (AGENTS.md rule 19), in English and Filipino.
//!
//! `name: "English" => "Filipino";` makes the function `strings::name()`.
//! Without `=>` both languages use the same words (names and music terms).

use std::sync::atomic::{AtomicBool, Ordering};

use mm_core::Language;

static FILIPINO: AtomicBool = AtomicBool::new(false);

/// Choose the language of every text from now on.
pub fn set_language(language: Language) {
    FILIPINO.store(language == Language::Filipino, Ordering::Relaxed);
}

fn pick<T>(english: T, filipino: T) -> T {
    if FILIPINO.load(Ordering::Relaxed) {
        filipino
    } else {
        english
    }
}

macro_rules! texts {
    ($($name:ident: $english:literal $(=> $filipino:literal)?;)*) => {
        $(pub fn $name() -> &'static str {
            texts!(@pick $english $(, $filipino)?)
        })*
    };
    (@pick $same:literal) => { $same };
    (@pick $english:literal, $filipino:literal) => { pick($english, $filipino) };
}

pub fn weekdays() -> [&'static str; 7] {
    pick(
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
        ["Lu", "Ma", "Mi", "Hu", "Bi", "Sa", "Li"],
    )
}

/// In the order the transpose panel handles them.
pub fn transpose_kinds() -> [&'static str; 5] {
    pick(
        [
            "For an instrument",
            "To a key",
            "By half steps (for a singer)",
            "By an interval",
            "All parts as they sound (concert pitch)",
        ],
        [
            "Para sa isang instrumento",
            "Papunta sa isang key",
            "Nang ilang half step (para sa mang-aawit)",
            "Nang isang interval",
            "Lahat ng parte ayon sa totoong tunog (concert pitch)",
        ],
    )
}

pub fn octaves() -> [&'static str; 3] {
    pick(
        ["One higher", "Same", "One lower"],
        ["Isang octave pataas", "Pareho", "Isang octave pababa"],
    )
}

pub fn take_kinds() -> [&'static str; 3] {
    pick(
        [
            "One note at a time",
            "Many notes (piano, guitar)",
            "Chord names",
        ],
        [
            "Isang nota sa bawat pagkakataon",
            "Maraming nota (piano, gitara)",
            "Pangalan ng mga chord",
        ],
    )
}

pub fn take_kind_hints() -> [&'static str; 3] {
    pick(
        [
            "",
            "This makes a draft. Yellow notes are unsure: please check them. It takes longer to write.",
            "Play full chords in a steady beat. You get each chord's name and its notes, not the melody.",
        ],
        [
            "",
            "Draft ang magagawa nito. Hindi sigurado ang mga dilaw na nota: pakisuri ang mga ito. Mas matagal itong isulat.",
            "Tumugtog ng buong chord sa pantay na beat. Makukuha mo ang pangalan at mga nota ng bawat chord, hindi ang himig.",
        ],
    )
}

/// Added to the title of the score.
pub fn take_kind_titles() -> [&'static str; 3] {
    pick(["", "draft", "chords"], ["", "draft", "mga chord"])
}

texts! {
    mic_asked: "Allow the microphone, then tap Listen again."
        => "Payagan ang mikropono, tapos pindutin ulit ang Makinig.";
    stopped: "Audio stopped (call, headphones or error). Tap again to restart."
        => "Huminto ang tunog (may tawag, headphones o error). Pindutin ulit para magsimula.";
    device_changed: "Headphones or speaker changed. Tap a button to restart sound."
        => "Nagbago ang headphones o speaker. Pumindot ng button para bumalik ang tunog.";
    device_lost: "The speaker or microphone went away (a call, or unplugged). Tap a button to restart sound."
        => "Nawala ang speaker o mikropono (may tawag, o natanggal sa saksak). Pumindot ng button para bumalik ang tunog.";
    mic_denied: "MusicMate may not use the microphone. Allow it in your phone's settings, then tap Listen."
        => "Hindi magamit ng MusicMate ang mikropono. Payagan ito sa settings ng phone mo, tapos pindutin ang Makinig.";
    no_device: "No speaker or microphone found."
        => "Walang nakitang speaker o mikropono.";
    cents: "cents";
    first_sound: "Tap to first audio callback"
        => "Mula pindot hanggang unang tunog";
    buffer: "Output buffer";
    error: "Error";
    score_title: "Sheet music test"
        => "Subok ng sheet music";
    score_piano: "Piano";
    score_violin: "Violin I (quartet)";
    score_clarinet: "Clarinet in B\u{266d}";
    score_show_label: "Show the test score for"
        => "Ipakita ang pansubok na piyesa para sa";
    score_label: "Sheet music";
    score_loading: "Drawing..."
        => "Iginuguhit...";
    score_time: "Drawn in"
        => "Naiguhit sa loob ng";
    score_bad_file: "This MusicXML file could not be read."
        => "Hindi mabasa ang MusicXML file na ito.";
    verovio_credit: "Music engraving by Verovio"
        => "Ang nota ay iginuhit ng Verovio";
    tuner_title: "MusicMate tuner";
    instrument: "Instrument"
        => "Instrumento";
    listen_label: "Start or stop listening to your instrument"
        => "Simulan o ihinto ang pakikinig sa instrumento mo";
    listen_start: "Listen"
        => "Makinig";
    listen_stop: "Stop listening"
        => "Ihinto ang pakikinig";
    tune_string: "Tune this string"
        => "Itono ang string na ito";
    written_note: "Written note"
        => "Nakasulat na nota";
    tone_label: "Play or stop a reference tone"
        => "Patugtugin o ihinto ang gabay na tono";
    tone_start: "Play tone"
        => "Patugtugin ang tono";
    tone_stop: "Stop tone"
        => "Ihinto ang tono";
    drone_label: "Play or stop a drone to tune against"
        => "Patugtugin o ihinto ang drone na gabay sa pagtono";
    drone_start: "Play drone"
        => "Patugtugin ang drone";
    drone_stop: "Stop drone"
        => "Ihinto ang drone";
    settings: "Settings";
    view: "Display"
        => "Itsura";
    view_needle: "Needle"
        => "Karayom";
    view_strobe: "Strobe";
    view_light: "Traffic light";
    names: "Note names"
        => "Pangalan ng mga nota";
    names_letters: "Letters (C D E)"
        => "Mga letra (C D E)";
    names_solfege: "Solfège (Do Re Mi)";
    names_both: "Both"
        => "Pareho";
    accidentals: "Black-key names"
        => "Pangalan ng itim na tiklado";
    sharps: "Sharps (C#)";
    flats: "Flats (Db)";
    pitch_shown: "Pitch shown"
        => "Ipinapakitang tono";
    concert: "Concert (sounding)"
        => "Concert (totoong tunog)";
    written: "Written (for my part)"
        => "Nakasulat (para sa parte ko)";
    a4: "A4 reference (Hz)"
        => "Batayang A4 (Hz)";
    a4_down: "Lower A4 by 1 hertz"
        => "Ibaba ang A4 nang 1 hertz";
    a4_up: "Raise A4 by 1 hertz"
        => "Itaas ang A4 nang 1 hertz";
    strings_mode: "Tune strings one by one"
        => "Itono ang mga string nang isa-isa";
    history: "Show pitch history"
        => "Ipakita ang mga nakaraang tono";
    class_mode: "Class mode"
        => "Pang-klase";
    class_help: "Add instruments, then tap Next for each student."
        => "Magdagdag ng mga instrumento, tapos pindutin ang Susunod na instrumento para sa bawat estudyante.";
    class_remove: "Remove from class list"
        => "Alisin sa listahan ng klase";
    class_add: "Add this instrument to the class list"
        => "Idagdag ang instrumentong ito sa listahan ng klase";
    class_next: "Next instrument"
        => "Susunod na instrumento";
    hints: "Ensemble hints"
        => "Mga tip sa pagtugtog nang sabay";
    hints_help: "In a chord, pure intervals sound best when tuned this far from the tuner's zero:"
        => "Sa isang chord, pinakamaganda ang tunog ng mga interval kapag ganito kalayo ang tono mula sa zero ng tuner:";
    hint_major_third: "Major third";
    hint_fifth: "Perfect fifth";
    hint_minor_third: "Minor third";
    light_waiting: "Play a note"
        => "Tumugtog ng nota";
    light_green: "In tune"
        => "Nasa tono";
    light_yellow: "Close"
        => "Malapit na";
    light_red: "Out of tune"
        => "Wala sa tono";
    too_high: "too high"
        => "masyadong mataas";
    too_low: "too low"
        => "masyadong mababa";
    audio_info: "Audio details"
        => "Detalye ng tunog";
    not_saved: "Settings could not be saved."
        => "Hindi na-save ang settings.";
    tab_tuner: "Tuner";
    tab_metronome: "Metronome";
    tabs_label: "Choose a tool"
        => "Pumili ng gamit";
    metronome_title: "MusicMate metronome";
    bpm: "BPM";
    tempo_label: "Tempo in beats per minute"
        => "Tempo sa beats per minute";
    slower_5: "5 beats per minute slower"
        => "Mas mabagal nang 5 beats per minute";
    slower_1: "1 beat per minute slower"
        => "Mas mabagal nang 1 beat per minute";
    faster_1: "1 beat per minute faster"
        => "Mas mabilis nang 1 beat per minute";
    faster_5: "5 beats per minute faster"
        => "Mas mabilis nang 5 beats per minute";
    tap: "Tap"
        => "Pindot";
    tap_label: "Tap this in time to set the tempo"
        => "Pindutin ito nang nasa tiyempo para itakda ang tempo";
    start: "Start"
        => "Simulan";
    stop: "Stop"
        => "Ihinto";
    start_label: "Start or stop the metronome"
        => "Simulan o ihinto ang metronome";
    flash_label: "Beat flash"
        => "Ilaw sa bawat beat";
    beats: "Beats per bar (groups like 2+3)"
        => "Beats sa bawat bar (o mga grupo gaya ng 2+3)";
    bad_meter: "Type beats like 4, or groups like 2+3 or 3+2+2 (up to 32 beats)."
        => "Mag-type ng beats gaya ng 4, o mga grupo gaya ng 2+3 o 3+2+2 (hanggang 32 beats).";
    accents: "Accents (tap a beat: strong, weak, silent)"
        => "Mga diin (pindutin ang beat: malakas, mahina, tahimik)";
    beat: "Beat";
    strong: "strong"
        => "malakas";
    weak: "weak"
        => "mahina";
    silent: "silent"
        => "tahimik";
    subdivision: "Subdivision"
        => "Hati ng beat";
    sub_none: "None"
        => "Wala";
    sub_eighths: "2";
    sub_triplets: "3";
    sub_sixteenths: "4";
    sub_swing: "Swing";
    sub_volume: "Subdivision volume"
        => "Lakas ng hati ng beat";
    sound: "Sound"
        => "Tunog";
    sound_click: "Click";
    sound_woodblock: "Woodblock";
    sound_cowbell: "Cowbell";
    vibrate: "Vibrate on each beat"
        => "Mag-vibrate sa bawat beat";
    speed_trainer: "Speed trainer"
        => "Pagsasanay sa bilis";
    speed_on: "Change the tempo as I play"
        => "Baguhin ang tempo habang tumutugtog ako";
    speed_start: "Start BPM"
        => "Simulang BPM";
    speed_step: "Add BPM (minus to slow down)"
        => "Dagdag na BPM (minus para bumagal)";
    speed_every: "Every this many bars"
        => "Tuwing ilang bar";
    speed_end: "End BPM"
        => "Huling BPM";
    gap_trainer: "Gap trainer"
        => "Pagsasanay sa katahimikan";
    gap_on: "Leave out some bars"
        => "Patahimikin ang ilang bar";
    gap_play: "Bars with sound"
        => "Mga bar na may tunog";
    gap_rest: "Silent bars after them"
        => "Mga tahimik na bar pagkatapos";
    presets: "Setlist";
    preset_name: "Name for this setup"
        => "Pangalan ng setup na ito";
    preset_save: "Save"
        => "I-save";
    preset_save_label: "Save this setup in the setlist"
        => "I-save ang setup na ito sa setlist";
    preset_load: "Use"
        => "Gamitin";
    preset_delete: "Delete"
        => "Burahin";
    preset_empty: "No saved setups yet."
        => "Wala pang naka-save na setup.";
    output_delay: "Speaker delay (subtracted from the flash)"
        => "Antala ng speaker (ibinabawas sa ilaw)";
    vibrate_failed: "Vibration did not work"
        => "Hindi gumana ang vibration";
    tab_drone: "Drone";
    drone_title: "MusicMate drone";
    drone_note: "Note"
        => "Nota";
    play_music: "Play"
        => "Patugtugin";
    drone_play_label: "Play or stop the drone"
        => "Patugtugin o ihinto ang drone";
    drone_sound: "Sound"
        => "Tunog";
    timbre_sine: "Pure"
        => "Payak";
    timbre_organ: "Organ";
    timbre_cello: "Cello";
    volume: "Volume"
        => "Lakas";
    drone_a4: "Tuned to A4 ="
        => "Nakatono sa A4 =";
    drone_a4_help: "Change A4 in the Tuner settings."
        => "Baguhin ang A4 sa settings ng Tuner.";
    tab_journal: "Journal"
        => "Talaan";
    journal_title: "Practice journal"
        => "Talaan ng ensayo";
    streak_day: "day in a row"
        => "araw na sunod-sunod";
    streak_days: "days in a row"
        => "araw na sunod-sunod";
    today: "Today"
        => "Ngayong araw";
    this_week: "This week"
        => "Ngayong linggo";
    minutes: "min";
    week_chart_label: "Minutes practised each day this week, Monday to Sunday"
        => "Minutong inensayo bawat araw ngayong linggo, Lunes hanggang Linggo";
    goals: "Goals"
        => "Mga layunin";
    goal_day: "Minutes per day (0 = no goal)"
        => "Minuto bawat araw (0 = walang layunin)";
    goal_week: "Minutes per week (0 = no goal)"
        => "Minuto bawat linggo (0 = walang layunin)";
    add_session: "Add practice by hand"
        => "Magdagdag ng ensayo nang mano-mano";
    add_minutes: "Minutes"
        => "Minuto";
    add_note: "Note"
        => "Paalala";
    add_save: "Save practice"
        => "I-save ang ensayo";
    recent: "Recent practice"
        => "Mga huling ensayo";
    no_sessions: "No practice yet. Use the tuner, metronome or drone for over a minute, or add practice by hand."
        => "Wala pang ensayo. Gamitin ang tuner, metronome o drone nang higit sa isang minuto, o magdagdag ng ensayo nang mano-mano.";
    source_tuner: "Tuner";
    source_metronome: "Metronome";
    source_drone: "Drone";
    source_manual: "By hand"
        => "Mano-mano";
    source_score: "Sheet music";
    tab_library: "Library"
        => "Aklatan";
    library_title: "Sheet music library"
        => "Aklatan ng sheet music";
    import: "Add sheet music (MusicXML, MXL, PDF, PNG, JPEG) or a recording (MP3, M4A, WAV, FLAC, OGG)"
        => "Magdagdag ng sheet music (MusicXML, MXL, PDF, PNG, JPEG) o recording (MP3, M4A, WAV, FLAC, OGG)";
    pick_reading: "Reading the files…"
        => "Binabasa ang mga file…";
    imported: "Added"
        => "Naidagdag";
    search: "Search title, composer, folder or tag"
        => "Hanapin ang pamagat, kompositor, folder o tag";
    all_folders: "All folders"
        => "Lahat ng folder";
    no_folder: "No folder"
        => "Walang folder";
    folder: "Folder";
    new_folder: "New folder name"
        => "Pangalan ng bagong folder";
    add_folder: "Add folder"
        => "Magdagdag ng folder";
    tags: "Tags (comma between)"
        => "Mga tag (kuwit sa pagitan)";
    edit: "Edit"
        => "Baguhin";
    delete: "Delete"
        => "Burahin";
    delete_label: "Delete this score from the library"
        => "Burahin ang piyesang ito sa aklatan";
    open_label: "Open"
        => "Buksan";
    library_empty: "Nothing here yet. Add a file above."
        => "Wala pang laman. Magdagdag ng file sa itaas.";
    nothing_found: "Nothing matches your search."
        => "Walang tumugma sa hinanap mo.";
    setlists: "Setlists"
        => "Mga setlist";
    new_setlist: "New setlist name"
        => "Pangalan ng bagong setlist";
    add_setlist: "Add setlist"
        => "Magdagdag ng setlist";
    add_to_setlist: "Add to setlist"
        => "Idagdag sa setlist";
    remove: "Remove"
        => "Alisin";
    remove_label: "Remove from this setlist"
        => "Alisin sa setlist na ito";
    back: "Back to library"
        => "Bumalik sa aklatan";
    pdf_loading: "Opening…"
        => "Binubuksan…";
    pdf_failed: "This PDF could not be shown."
        => "Hindi maipakita ang PDF na ito.";
    pages: "page(s)"
        => "pahina";
    kind_musicxml: "MusicXML";
    kind_mxl: "MusicXML (zipped)";
    kind_pdf: "PDF";
    kind_image: "Photo"
        => "Larawan";
    kind_audio: "Recording";
    delete_sure: "Tap again to delete"
        => "Pindutin ulit para burahin";
    pdf_credit: "PDFs shown with pdf.js (Apache-2.0)"
        => "Ipinapakita ang mga PDF gamit ang pdf.js (Apache-2.0)";

    // Theory Quest (T1.13)
    tab_quest: "Quest";
    quest_title: "Theory Quest";
    xp: "XP";
    best: "best"
        => "pinakamataas";
    locked: "Locked: pass the level before it"
        => "Naka-lock: ipasa muna ang level bago nito";
    play: "Play"
        => "Laruin";
    play_label: "Play this level"
        => "Laruin ang level na ito";
    review_due: "Time to review"
        => "Oras nang magbalik-aral";
    certificate: "Certificate: you finished"
        => "Sertipiko: natapos mo ang";
    placement: "Already know some theory? Take the placement test"
        => "May alam ka na ba sa theory? Kunin ang placement test";
    placement_done: "Placement done. You start in"
        => "Tapos na ang placement test. Magsisimula ka sa";
    read_lesson: "Read the lesson"
        => "Basahin ang aralin";
    lesson_soon: "The lesson for this level is not linked yet."
        => "Wala pang nakakabit na aralin sa level na ito.";
    quit: "Back to the map"
        => "Bumalik sa mapa";
    next: "Next"
        => "Susunod";
    right: "Right!"
        => "Tama!";
    wrong: "Not quite. The answer is"
        => "Hindi pa tama. Ang sagot ay";
    round_done: "Round finished"
        => "Tapos na ang round";
    passed: "Passed! Next level unlocked."
        => "Pasado! Bukas na ang susunod na level.";
    not_passed: "Get 80% to pass. Try again!"
        => "Kailangan ng 80% para pumasa. Subukan ulit!";
    new_badge: "New badge"
        => "Bagong badge";
    game_note_catcher: "Note Catcher";
    game_rhythm: "Rhythm Runner";
    game_key_builder: "Key Builder";
    game_circle: "Circle of Fifths";
    game_quiz: "Quiz";
    game_ear_gym: "Ear Gym";
    game_workshop: "Composer's Workshop";
    q_minor_signature: "Which minor key has this key signature?"
        => "Aling minor key ang may ganitong key signature?";
    q_relative: "Which minor key has the same key signature as"
        => "Aling minor key ang kapareho ng key signature ng";
    q_interval: "Which interval is this?"
        => "Anong interval ito?";
    q_chord: "Which chord is this?"
        => "Anong chord ito?";
    q_inversion: "Which position is this chord in? The lowest note is first."
        => "Nasa anong posisyon ang chord na ito? Nauuna ang pinakamababang nota.";
    q_which_chord: "Which chord is"
        => "Aling chord ang";
    q_which_is: "Which scale is"
        => "Aling scale ang";
    q_in: "in"
        => "sa";
    q_meter: "How many beats do you feel in one bar of"
        => "Ilang beat ang nararamdaman mo sa isang bar ng";
    q_fastest: "Which tempo word is the fastest?"
        => "Aling salita sa tempo ang pinakamabilis?";
    q_slowest: "Which tempo word is the slowest?"
        => "Aling salita sa tempo ang pinakamabagal?";
    q_cadence: "Which cadence is this?"
        => "Anong cadence ito?";
    q_mode: "Which mode is this?"
        => "Anong mode ito?";
    q_dominant: "Which dominant 7th chord leads to"
        => "Aling dominant 7th chord ang papunta sa";
    q_hear_interval: "Listen. How far apart are the two notes?"
        => "Makinig. Gaano kalayo ang dalawang nota sa isa't isa?";
    q_hear_chord: "Listen. What kind of chord is it?"
        => "Makinig. Anong uri ng chord ito?";
    q_hear_scale: "Listen. Which scale is it?"
        => "Makinig. Aling scale ito?";
    q_hear_melody: "Listen. Which notes did you hear? The first note is"
        => "Makinig. Anong mga nota ang narinig mo? Ang unang nota ay";
    q_hear_rhythm: "Listen. Which rhythm is it?"
        => "Makinig. Aling ritmo ito?";
    q_voices: "Four voices sing two chords. What is wrong?"
        => "Apat na boses ang kumakanta ng dalawang chord. Ano ang mali?";
    scale_natural_minor: "natural minor";
    scale_harmonic_minor: "harmonic minor";
    scale_melodic_minor: "melodic minor (going up)"
        => "melodic minor (paakyat)";
    play_sound: "▶ Play the sound"
        => "▶ Patugtugin";
    play_sound_label: "Play the sound"
        => "Patugtugin ang tunog";
    voice: "Voice"
        => "Boses";
    voice_chord: "Chord";
    voice_range: "Can sing"
        => "Kayang kantahin";
    q_note: "What is this note?"
        => "Anong nota ito?";
    q_count: "How many beats (quarter notes) are in this bar?"
        => "Ilang beat (quarter notes) ang nasa bar na ito?";
    q_rhythm: "Listen to one bar of clicks, then tap each note on the next bar."
        => "Makinig sa isang bar ng clicks, tapos pindutin ang bawat nota sa susunod na bar.";
    q_half_up: "What is a half step up from"
        => "Ano ang isang half step pataas mula sa";
    q_half_down: "What is a half step down from"
        => "Ano ang isang half step pababa mula sa";
    q_step: "Half step or whole step?"
        => "Half step o whole step?";
    q_scale: "Which is the major scale of"
        => "Alin ang major scale ng";
    q_signature: "Which major key has this key signature?"
        => "Aling major key ang may ganitong key signature?";
    no_sharps_flats: "No sharps or flats"
        => "Walang sharps o flats";
    q_circle_cw: "Going clockwise (one more sharp), which key comes after"
        => "Pakanan sa bilog (dagdag ng isang sharp), aling key ang kasunod ng";
    q_circle_acw: "Going anticlockwise (one more flat), which key comes after"
        => "Pakaliwa sa bilog (dagdag ng isang flat), aling key ang kasunod ng";
    staff_label: "A note on the staff"
        => "Isang nota sa staff";
    treble: "Treble clef";
    bass: "Bass clef";
    circle_label: "Circle of fifths with the start key marked"
        => "Circle of fifths na may marka ang simulang key";
    start_rhythm: "Start"
        => "Simulan";
    tap_note: "Tap"
        => "Pindot";
    tap_note_label: "Tap on each note"
        => "Pumindot sa bawat nota";
    listen: "Listen…"
        => "Makinig…";
    now_tap: "Now tap!"
        => "Pumindot na!";
    perfect: "Perfect"
        => "Perpekto";
    good: "Good"
        => "Magaling";
    early: "Early"
        => "Maaga";
    late: "Late"
        => "Huli";
    miss: "Missed"
        => "Nalaktawan";
    extra_taps: "extra tap(s)"
        => "sobrang pindot";
    len_eighth: "eighth";
    len_quarter: "quarter";
    len_dotted_quarter: "dotted quarter";
    len_half: "half";
    len_dotted_half: "dotted half";
    len_whole: "whole";
    beats_in_bar: "beats in the bar"
        => "beats sa bar";
    rhythm_wrong: "Not quite in time. Try the next one!"
        => "Hindi pa nasa tiyempo. Subukan ang susunod!";

    // Settings and About (T1.14)
    settings_about: "Settings and about"
        => "Settings at tungkol sa app";
    language: "Language" => "Wika";
    text_size: "Text size"
        => "Laki ng letra";
    text_normal: "Normal"
        => "Karaniwan";
    text_large: "Large"
        => "Malaki";
    text_largest: "Largest"
        => "Pinakamalaki";
    colours: "Colours"
        => "Kulay";
    light: "Light"
        => "Maliwanag";
    dark: "Dark"
        => "Madilim";
    about: "About MusicMate"
        => "Tungkol sa MusicMate";
    version: "Version"
        => "Bersyon";
    credits: "MusicMate is built with these open-source parts. Thank you to their authors."
        => "Ginawa ang MusicMate gamit ang mga open-source na bahaging ito. Salamat sa mga may-akda nila.";

    // Scan pages (T2.4)
    scan_title: "Scan sheet music"
        => "Mag-scan ng sheet music";
    scan_pick: "Choose photos of the pages, or a PDF"
        => "Pumili ng mga larawan ng pahina, o isang PDF";
    scan_hint: "Hold the phone straight over the page, with the whole page inside the photo and good light."
        => "Itapat nang tuwid ang phone sa pahina, kita ang buong pahina sa larawan, at may sapat na ilaw.";
    page: "Page"
        => "Pahina";
    page_ok: "Looks good"
        => "Maayos";
    page_pdf: "PDF added"
        => "Naidagdag ang PDF";
    photo_unreadable: "This is not a photo we can open."
        => "Hindi ito larawan na kaya naming buksan.";
    photo_small: "The photo is too small. Move closer or use a higher camera setting."
        => "Masyadong maliit ang larawan. Lumapit o gumamit ng mas mataas na setting ng camera.";
    photo_blurry: "The photo is blurry. Hold still and tap the page to focus."
        => "Malabo ang larawan. Huwag gumalaw at pindutin ang pahina para mag-focus.";
    photo_dark: "The photo is too dark. Find more light."
        => "Masyadong madilim ang larawan. Humanap ng mas maliwanag na lugar.";
    retake: "Remove and retake"
        => "Alisin at kunan ulit";
    scan_button: "Scan"
        => "I-scan";
    scan_not_yet: "Scanning needs the MusicMate server, which is not online yet. Nothing has been sent."
        => "Kailangan ng pag-scan ang MusicMate server, na hindi pa online. Walang naipadala.";
    scan_fix_first: "Retake the pages marked above first."
        => "Kunan muna ulit ang mga pahinang may marka sa itaas.";

    // Score playback (T2.5)
    play_speed: "Speed"
        => "Bilis";
    play_from: "Start at bar"
        => "Magsimula sa bar";
    play_loop: "Loop bars"
        => "Ulitin ang mga bar";
    play_loop_to: "to bar"
        => "hanggang bar";
    play_count_in: "Count in 4 beats"
        => "Bumilang muna ng 4 na beat";
    play_mute: "Mute"
        => "Patahimikin";
    play_solo: "Solo";
    play_solo_label: "Play only"
        => "Patugtugin lang ang";
    play_bar: "Bar";
    play_counting: "Counting in..."
        => "Bumibilang...";
    play_sound_note: "Playback uses a simple built-in sound."
        => "Simpleng tunog na kasama sa app ang gamit sa pagpapatugtog.";

    // Review mode (T2.6)
    review_hint: "Tap a note to change it. Then drag it up or down, or use the buttons."
        => "Pindutin ang nota para baguhin ito. Tapos hilahin ito pataas o pababa, o gamitin ang mga button.";
    review_left: "Bars to check"
        => "Mga bar na susuriin";
    review_next: "Next bar to check"
        => "Susunod na bar na susuriin";
    review_keep: "Keep this bar"
        => "Panatilihin ang bar na ito";
    review_too_long: "too many beats"
        => "sobra ang beats";
    review_too_short: "too few beats"
        => "kulang ang beats";
    review_undo: "Undo"
        => "I-undo";
    review_photo: "Compare with photo"
        => "Ihambing sa larawan";
    review_no_photo: "No photo"
        => "Walang larawan";
    edit_up: "Up"
        => "Pataas";
    edit_down: "Down"
        => "Pababa";
    edit_sharper: "Sharper";
    edit_flatter: "Flatter";
    edit_longer: "Longer"
        => "Mas mahaba";
    edit_shorter: "Shorter"
        => "Mas maikli";
    edit_dot: "Dot"
        => "Tuldok";
    edit_repeat: "Add same note"
        => "Idagdag ang parehong nota";
    edit_remove: "Remove"
        => "Alisin";

    // Touch editor (T3.2)
    redo: "Redo"
        => "I-redo";
    edit_more: "More changes"
        => "Iba pang pagbabago";
    edit_this_note: "This note"
        => "Ang notang ito";
    edit_to_rest: "Make it a rest"
        => "Gawing rest";
    edit_to_note: "Make it a note"
        => "Gawing nota";
    edit_tie: "Tie to next note"
        => "I-tie sa susunod na nota";
    edit_slur: "Slur";
    edit_slur_hint: "Now tap the last note of the slur."
        => "Pindutin naman ang huling nota ng slur.";
    edit_loudness: "Loudness mark"
        => "Marka ng lakas";
    edit_none: "none"
        => "wala";
    edit_lyric: "Words to sing"
        => "Mga salitang kakantahin";
    edit_chord: "Chord symbol"
        => "Simbolo ng chord";
    edit_chord_hint: "like F#m7; empty removes it"
        => "gaya ng F#m7; iwanang walang laman para alisin";
    edit_set: "Set"
        => "Itakda";
    edit_whole: "Whole score"
        => "Buong piyesa";
    edit_from_bar: "From bar"
        => "Mula sa bar";
    edit_title: "Title"
        => "Pamagat";
    edit_composer: "Composer"
        => "Kompositor";
    edit_tempo: "Tempo (quarter notes a minute)"
        => "Tempo (quarter notes kada minuto)";
    edit_time: "Time signature (like 3/4)"
        => "Time signature (gaya ng 3/4)";
    edit_not_read: "I can't read that. Check the example."
        => "Hindi ko ito mabasa. Tingnan ang halimbawa.";

    // Transpose (T2.7)
    transpose: "Transpose"
        => "I-transpose";
    transpose_how: "How"
        => "Paano";

    all_parts: "All parts"
        => "Lahat ng parte";
    part: "Part"
        => "Parte";
    key: "Key";
    half_steps: "Half steps (minus is lower)"
        => "Half steps (minus kung pababa)";
    interval: "Interval";
    direction: "Direction"
        => "Direksyon";
    octave: "Octave";
    transpose_save: "Save as a new score"
        => "I-save bilang bagong piyesa";
    transposed: "Added to your library"
        => "Naidagdag sa aklatan mo";
    unplayable: "Red notes are too low or too high for"
        => "Ang mga pulang nota ay masyadong mababa o mataas para sa";

    // Export (T2.8)
    export: "Export"
        => "I-export";
    export_label: "Export as"
        => "I-export bilang";
    export_pdf: "PDF (print)";
    export_musicxml: "MusicXML (MuseScore)";
    export_mxl: "MXL (small MusicXML)"
        => "MXL (maliit na MusicXML)";
    export_midi: "MIDI";
    export_wav: "WAV (sound)"
        => "WAV (tunog)";
    exporting: "Making the file..."
        => "Ginagawa ang file...";
    exported: "Saved in Downloads"
        => "Na-save sa Downloads";
    open_musescore: "Open in MuseScore"
        => "Buksan sa MuseScore";
    not_opened: "No app opened it. Install MuseScore, then open the file from Downloads."
        => "Walang app na nakapagbukas nito. I-install ang MuseScore, tapos buksan ang file mula sa Downloads.";

    // Earlier versions (T3.3)
    versions: "Earlier versions"
        => "Mga naunang bersyon";
    versions_hint: "Each change is saved at once. Tap a time to bring back the score from just before that change. You can undo this."
        => "Nase-save agad ang bawat pagbabago. Pumindot ng oras para ibalik ang piyesa bago ang pagbabagong iyon. Puwede mo itong i-undo.";
    version_restore: "Bring back the score from"
        => "Ibalik ang piyesa mula noong";

    // Listen & Write (T3.4)
    take: "Write down what I play"
        => "Isulat ang tinutugtog ko";
    take_hint: "Start right on the first beat. The app writes the notes as a score that you can fix."
        => "Magsimula mismo sa unang beat. Isusulat ng app ang mga nota bilang piyesa na puwede mong ayusin.";
    take_beats: "Beats in a bar"
        => "Beats sa isang bar";
    take_speed: "Speed in beats a minute (leave empty if you don't know)"
        => "Bilis sa beats kada minuto (iwanang walang laman kung hindi mo alam)";
    take_tune: "My tune"
        => "Himig ko";
    take_record: "Record"
        => "Mag-record";
    take_stop: "Stop and write"
        => "Ihinto at isulat";
    take_recording: "Recording"
        => "Nagre-record";
    take_writing: "Writing the notes..."
        => "Isinusulat ang mga nota...";
    take_saved: "Saved in the library"
        => "Na-save sa aklatan";
    take_again: "Write the last recording again"
        => "Isulat ulit ang huling recording";
    take_asked: "Allow the microphone, then tap Record again."
        => "Payagan ang mikropono, tapos pindutin ulit ang button.";
    take_open: "Open"
        => "Buksan";
    take_what: "What you play"
        => "Ang tinutugtog mo";


    // Slow-down player (T3.8).
    rec_opening: "Opening the recording..."
        => "Binubuksan ang recording...";
    rec_place: "Place in the recording"
        => "Lugar sa recording";
    rec_pitch: "Pitch"
        => "Tono";
    rec_as_recorded: "as recorded"
        => "gaya ng na-record";
    rec_semitones: "half steps";
    rec_lower: "One half step lower"
        => "Isang half step pababa";
    rec_higher: "One half step higher"
        => "Isang half step pataas";
    rec_loop_start: "Loop starts here"
        => "Dito magsisimula ang ulit";
    rec_loop_end: "Loop ends here"
        => "Dito matatapos ang ulit";
    rec_no_loop: "No loop"
        => "Walang ulit";
    rec_looping: "Repeating"
        => "Inuulit";
    rec_loop_from: "The loop starts at"
        => "Nagsisimula ang ulit sa";
    rec_loop_next: "Now go to its end and tap \"Loop ends here\"."
        => "Pumunta naman sa dulo nito at pindutin ang \"Dito matatapos ang ulit\".";
    rec_mark: "Mark this place"
        => "Markahan ang lugar na ito";
    rec_go: "Go to"
        => "Pumunta sa";

    // Fingering charts (T4.3)
    fingering: "Fingering";
    fingering_chart: "Fingering chart";
    fingering_tap: "Tap a note to see how to play it."
        => "Pindutin ang nota para makita kung paano ito tugtugin.";
    fingering_out: "This note is outside the instrument's range."
        => "Hindi abot ng instrumento ang notang ito.";
    fingering_sounds: "sounds"
        => "tunog ay";
    fingering_check: "These charts have not been checked by a teacher yet. If one looks wrong, trust your teacher."
        => "Hindi pa nasusuri ng guro ang mga chart na ito. Kung mukhang mali ang isa, sundin ang guro mo.";
    string: "string";
    fret: "fret";
    finger: "finger"
        => "daliri";
    half_steps_up: "half steps up"
        => "half steps pataas";
    or: "or"
        => "o";

    // Sight-reading and the practice recorder (T4.4, T4.5)
    sight: "Sight-reading exercise"
        => "Pagsasanay sa sight-reading";
    sight_level: "Level";
    sight_new: "New exercise"
        => "Bagong pagsasanay";
    check: "Check my playing"
        => "Suriin ang tugtog ko";
    check_hint: "You hear one bar of beeps, then play. Play one note at a time, near the microphone."
        => "Makakarinig ka ng isang bar ng beep, tapos tumugtog ka. Isang nota lang sa bawat pagkakataon, malapit sa mikropono.";
    check_start: "Record and check"
        => "Mag-record at suriin";
    check_stop: "Stop"
        => "Ihinto";
    check_play_now: "Play now! Press Stop when you are done."
        => "Tumugtog na! Pindutin ang Ihinto kapag tapos ka na.";
    check_busy: "Checking your playing..."
        => "Sinusuri ang tugtog mo...";
    check_listen: "Hear my recording"
        => "Pakinggan ang recording ko";
    check_good: "notes were good"
        => "nota ang tama";
    check_speed: "Your speed"
        => "Bilis mo";
    check_tuning: "Your tuning"
        => "Tono mo";
    check_extra: "Extra notes"
        => "Mga sobrang nota";
    check_missed: "not heard"
        => "hindi narinig";
    check_heard: "I heard"
        => "Ang narinig ko ay";
    check_high: "cents too high"
        => "cents na masyadong mataas";
    check_low: "cents too low"
        => "cents na masyadong mababa";
    check_graph: "Graph of your tuning, note by note; the list below says the same"
        => "Graph ng tono mo, bawat nota; pareho ang sinasabi ng listahan sa ibaba";
    check_legend: "Higher dots are sharper, lower dots are flatter; the green band is in tune. A ring means early or late, a cross means wrong or not heard. The numbers below are bars. The same notes are red in the music."
        => "Mas mataas ang tono ng mga tuldok sa itaas, mas mababa ang mga nasa ibaba; nasa tono ang berdeng bahagi. Ang bilog ay maaga o huli, ang ekis ay mali o hindi narinig. Ang mga numero sa ibaba ay ang mga bar. Pula sa piyesa ang parehong mga nota.";

    // Full screen pages (T4.6)
    pages_open: "Full screen pages (for a page pedal)"
        => "Buong screen na mga pahina (para sa page pedal)";
    pages_title: "Pages. Turn with a pedal, the arrow keys or a tap."
        => "Mga pahina. Lumipat gamit ang pedal, mga arrow key o pindot.";
    page_next: "Next page"
        => "Susunod na pahina";
    page_back: "Page before"
        => "Nakaraang pahina";
    close: "Close"
        => "Isara";

    // Rhythm trainer, chord and scale dictionary (T4.7)
    rhythm: "Rhythm trainer"
        => "Pagsasanay sa ritmo";
    rhythm_hint: "Press Start, listen to one bar of clicks, then tap every note. Use the phone's speaker or a cable: Bluetooth sound comes too late."
        => "Pindutin ang Simulan, makinig sa isang bar ng clicks, tapos pumindot sa bawat nota. Gamitin ang speaker ng phone o may kableng headphones: huli ang tunog ng Bluetooth.";
    rhythm_good: "notes in time"
        => "nota ang nasa tiyempo";
    rhythm_note: "note"
        => "nota";
    dictionary: "Chord and scale dictionary"
        => "Diksiyonaryo ng chord at scale";
    dictionary_root: "Root note";
    dictionary_kind: "Scale or chord"
        => "Scale o chord";
    dictionary_scale: "Scale";
    dictionary_chord: "Chord";
    dictionary_notes: "Notes"
        => "Mga nota";
    dictionary_steps: "Steps"
        => "Mga hakbang";
    dictionary_hint: "Steps are counted in the major scale of the root: b3 is the third note, a half step lower."
        => "Binibilang ang mga hakbang sa major scale ng root: ang b3 ay ang ikatlong nota, na mas mababa nang isang half step.";
    account: "Account";
    sign_in_hint: "You only need this to share a score. We send a code to your email; there is no password."
        => "Kailangan lang ito para magbahagi ng piyesa. Magpapadala kami ng code sa email mo; walang password.";
    your_email: "Your email"
        => "Email mo";
    send_code: "Send me a code"
        => "Padalhan ako ng code";
    code_sent: "We sent you an email. Type the code from it here. Look in Spam too."
        => "Nagpadala kami ng email. I-type dito ang code na nandoon. Tingnan din ang Spam.";
    your_code: "Code from the email"
        => "Code mula sa email";
    sign_in: "Sign in"
        => "Mag-sign in";
    sign_out: "Sign out"
        => "Mag-sign out";
    signed_in: "You are signed in."
        => "Naka-sign in ka.";
    signed_out_here: "Signed out on this device. The server could not be told."
        => "Naka-sign out na sa device na ito. Hindi naabisuhan ang server.";
    not_remembered: "Signed in, but only until you close the app."
        => "Naka-sign in, pero hanggang isara mo lang ang app.";
    asking_server: "Asking the server. The first time can take a minute."
        => "Kinakausap ang server. Maaaring umabot ng isang minuto sa unang beses.";
    no_server: "The server can't be reached. Check your internet and try again."
        => "Hindi maabot ang server. Tingnan ang internet mo at subukan ulit.";
    server_problem: "The server had a problem. Try again later."
        => "Nagkaproblema ang server. Subukan ulit mamaya.";
    sign_in_again: "Please sign in again."
        => "Mag-sign in ulit.";
    wrong_code: "That code is wrong or too old. Check it, or ask for a new one."
        => "Mali o luma na ang code. Tingnan ulit, o humingi ng bago.";
    too_many_tries: "Too many tries. Look for the newest code in your email, or wait 15 minutes."
        => "Masyadong maraming subok. Hanapin ang pinakabagong code sa email mo, o maghintay ng 15 minuto.";
    sign_in_off: "Signing in is not available yet."
        => "Hindi pa puwedeng mag-sign in.";
    too_big_to_share: "This score is too big to share."
        => "Masyadong malaki ang piyesang ito para ibahagi.";
    share: "Share"
        => "Ibahagi";
    share_hint: "This sends the score to our server and makes a link. Anyone with the link can see and play it, until you remove it."
        => "Ipapadala nito ang piyesa sa server namin at gagawa ng link. Makikita at mapapatugtog ito ng sinumang may link, hanggang alisin mo.";
    have_rights: "Yes, I have the right to share this music"
        => "Oo, may karapatan akong ibahagi ang musikang ito";
    make_link: "Make a link"
        => "Gumawa ng link";
    link_ready: "Your link is ready. Copy it now: it is shown only once."
        => "Handa na ang link mo. Kopyahin na ngayon: isang beses lang itong ipapakita.";
    link: "Link";
    copy_link: "Copy"
        => "Kopyahin";
    copied: "Copied."
        => "Nakopya na.";
    copy_by_hand: "Press and hold the link to copy it."
        => "Pindutin nang matagal ang link para kopyahin.";
    my_links: "My links"
        => "Mga link ko";
    no_links: "You have no links."
        => "Wala kang link.";
    remove_link: "Remove"
        => "Alisin";
    link_removed: "Removed. The link no longer works."
        => "Naalis na. Hindi na gumagana ang link.";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_language_is_used() {
        set_language(Language::Filipino);
        assert_eq!((stop(), octaves()[1], bpm()), ("Ihinto", "Pareho", "BPM"));
        set_language(Language::English);
        assert_eq!((stop(), octaves()[1], bpm()), ("Stop", "Same", "BPM"));
    }
}
