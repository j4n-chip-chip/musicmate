//! Every text the user sees (AGENTS.md rule 19).

pub const MIC_ASKED: &str = "Allow the microphone, then tap Listen again.";
pub const STOPPED: &str = "Audio stopped (call, headphones or error). Tap again to restart.";
pub const DEVICE_CHANGED: &str = "Headphones or speaker changed. Tap a button to restart sound.";
pub const DEVICE_LOST: &str =
    "The speaker or microphone went away (a call, or unplugged). Tap a button to restart sound.";
pub const MIC_DENIED: &str =
    "MusicMate may not use the microphone. Allow it in your phone's settings, then tap Listen.";
pub const NO_DEVICE: &str = "No speaker or microphone found.";
pub const CENTS: &str = "cents";
pub const FIRST_SOUND: &str = "Tap to first audio callback";
pub const BUFFER: &str = "Output buffer";
pub const ERROR: &str = "Error";
pub const SCORE_TITLE: &str = "Sheet music test";
pub const SCORE_PIANO: &str = "Piano";
pub const SCORE_VIOLIN: &str = "Violin I (quartet)";
pub const SCORE_CLARINET: &str = "Clarinet in B\u{266d}";
pub const SCORE_SHOW_LABEL: &str = "Show the test score for";
pub const SCORE_LABEL: &str = "Sheet music";
pub const SCORE_LOADING: &str = "Drawing...";
pub const SCORE_TIME: &str = "Drawn in";
pub const SCORE_BAD_FILE: &str = "This MusicXML file could not be read.";
pub const VEROVIO_CREDIT: &str = "Music engraving by Verovio";
pub const TUNER_TITLE: &str = "MusicMate tuner";
pub const INSTRUMENT: &str = "Instrument";
pub const LISTEN_LABEL: &str = "Start or stop listening to your instrument";
pub const LISTEN_START: &str = "Listen";
pub const LISTEN_STOP: &str = "Stop listening";
pub const TUNE_STRING: &str = "Tune this string";
pub const WRITTEN_NOTE: &str = "Written note";
pub const TONE_LABEL: &str = "Play or stop a reference tone";
pub const TONE_START: &str = "Play tone";
pub const TONE_STOP: &str = "Stop tone";
pub const DRONE_LABEL: &str = "Play or stop a drone to tune against";
pub const DRONE_START: &str = "Play drone";
pub const DRONE_STOP: &str = "Stop drone";
pub const SETTINGS: &str = "Settings";
pub const VIEW: &str = "Display";
pub const VIEW_NEEDLE: &str = "Needle";
pub const VIEW_STROBE: &str = "Strobe";
pub const VIEW_LIGHT: &str = "Traffic light";
pub const NAMES: &str = "Note names";
pub const NAMES_LETTERS: &str = "Letters (C D E)";
pub const NAMES_SOLFEGE: &str = "Solfège (Do Re Mi)";
pub const NAMES_BOTH: &str = "Both";
pub const ACCIDENTALS: &str = "Black-key names";
pub const SHARPS: &str = "Sharps (C#)";
pub const FLATS: &str = "Flats (Db)";
pub const PITCH_SHOWN: &str = "Pitch shown";
pub const CONCERT: &str = "Concert (sounding)";
pub const WRITTEN: &str = "Written (for my part)";
pub const A4: &str = "A4 reference (Hz)";
pub const A4_DOWN: &str = "Lower A4 by 1 hertz";
pub const A4_UP: &str = "Raise A4 by 1 hertz";
pub const STRINGS_MODE: &str = "Tune strings one by one";
pub const HISTORY: &str = "Show pitch history";
pub const CLASS_MODE: &str = "Class mode";
pub const CLASS_HELP: &str = "Add instruments, then tap Next for each student.";
pub const CLASS_REMOVE: &str = "Remove from class list";
pub const CLASS_ADD: &str = "Add this instrument to the class list";
pub const CLASS_NEXT: &str = "Next instrument";
pub const HINTS: &str = "Ensemble hints";
pub const HINTS_HELP: &str =
    "In a chord, pure intervals sound best when tuned this far from the tuner's zero:";
pub const HINT_MAJOR_THIRD: &str = "Major third";
pub const HINT_FIFTH: &str = "Perfect fifth";
pub const HINT_MINOR_THIRD: &str = "Minor third";
pub const LIGHT_WAITING: &str = "Play a note";
pub const LIGHT_GREEN: &str = "In tune";
pub const LIGHT_YELLOW: &str = "Close";
pub const LIGHT_RED: &str = "Out of tune";
pub const TOO_HIGH: &str = "too high";
pub const TOO_LOW: &str = "too low";
pub const AUDIO_INFO: &str = "Audio details";
pub const NOT_SAVED: &str = "Settings could not be saved.";
pub const TAB_TUNER: &str = "Tuner";
pub const TAB_METRONOME: &str = "Metronome";
pub const TABS_LABEL: &str = "Choose a tool";
pub const METRONOME_TITLE: &str = "MusicMate metronome";
pub const BPM: &str = "BPM";
pub const TEMPO_LABEL: &str = "Tempo in beats per minute";
pub const SLOWER_5: &str = "5 beats per minute slower";
pub const SLOWER_1: &str = "1 beat per minute slower";
pub const FASTER_1: &str = "1 beat per minute faster";
pub const FASTER_5: &str = "5 beats per minute faster";
pub const TAP: &str = "Tap";
pub const TAP_LABEL: &str = "Tap this in time to set the tempo";
pub const START: &str = "Start";
pub const STOP: &str = "Stop";
pub const START_LABEL: &str = "Start or stop the metronome";
pub const FLASH_LABEL: &str = "Beat flash";
pub const BEATS: &str = "Beats per bar (groups like 2+3)";
pub const BAD_METER: &str = "Type beats like 4, or groups like 2+3 or 3+2+2 (up to 32 beats).";
pub const ACCENTS: &str = "Accents (tap a beat: strong, weak, silent)";
pub const BEAT: &str = "Beat";
pub const STRONG: &str = "strong";
pub const WEAK: &str = "weak";
pub const SILENT: &str = "silent";
pub const SUBDIVISION: &str = "Subdivision";
pub const SUB_NONE: &str = "None";
pub const SUB_EIGHTHS: &str = "2";
pub const SUB_TRIPLETS: &str = "3";
pub const SUB_SIXTEENTHS: &str = "4";
pub const SUB_SWING: &str = "Swing";
pub const SUB_VOLUME: &str = "Subdivision volume";
pub const SOUND: &str = "Sound";
pub const SOUND_CLICK: &str = "Click";
pub const SOUND_WOODBLOCK: &str = "Woodblock";
pub const SOUND_COWBELL: &str = "Cowbell";
pub const VIBRATE: &str = "Vibrate on each beat";
pub const SPEED_TRAINER: &str = "Speed trainer";
pub const SPEED_ON: &str = "Change the tempo as I play";
pub const SPEED_START: &str = "Start BPM";
pub const SPEED_STEP: &str = "Add BPM (minus to slow down)";
pub const SPEED_EVERY: &str = "Every this many bars";
pub const SPEED_END: &str = "End BPM";
pub const GAP_TRAINER: &str = "Gap trainer";
pub const GAP_ON: &str = "Leave out some bars";
pub const GAP_PLAY: &str = "Bars with sound";
pub const GAP_REST: &str = "Silent bars after them";
pub const PRESETS: &str = "Setlist";
pub const PRESET_NAME: &str = "Name for this setup";
pub const PRESET_SAVE: &str = "Save";
pub const PRESET_SAVE_LABEL: &str = "Save this setup in the setlist";
pub const PRESET_LOAD: &str = "Use";
pub const PRESET_DELETE: &str = "Delete";
pub const PRESET_EMPTY: &str = "No saved setups yet.";
pub const OUTPUT_DELAY: &str = "Speaker delay (subtracted from the flash)";
pub const VIBRATE_FAILED: &str = "Vibration did not work";
pub const TAB_DRONE: &str = "Drone";
pub const DRONE_TITLE: &str = "MusicMate drone";
pub const DRONE_NOTE: &str = "Note";
pub const DRONE_PLAY: &str = "Play";
pub const DRONE_PLAY_LABEL: &str = "Play or stop the drone";
pub const DRONE_SOUND: &str = "Sound";
pub const TIMBRE_SINE: &str = "Pure";
pub const TIMBRE_ORGAN: &str = "Organ";
pub const TIMBRE_CELLO: &str = "Cello";
pub const VOLUME: &str = "Volume";
pub const DRONE_A4: &str = "Tuned to A4 =";
pub const DRONE_A4_HELP: &str = "Change A4 in the Tuner settings.";
pub const TAB_JOURNAL: &str = "Journal";
pub const JOURNAL_TITLE: &str = "Practice journal";
pub const STREAK_DAY: &str = "day in a row";
pub const STREAK_DAYS: &str = "days in a row";
pub const TODAY: &str = "Today";
pub const THIS_WEEK: &str = "This week";
pub const MINUTES: &str = "min";
pub const WEEK_CHART_LABEL: &str = "Minutes practised each day this week, Monday to Sunday";
pub const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
pub const GOALS: &str = "Goals";
pub const GOAL_DAY: &str = "Minutes per day (0 = no goal)";
pub const GOAL_WEEK: &str = "Minutes per week (0 = no goal)";
pub const ADD_SESSION: &str = "Add practice by hand";
pub const ADD_MINUTES: &str = "Minutes";
pub const ADD_NOTE: &str = "Note";
pub const ADD_SAVE: &str = "Save practice";
pub const RECENT: &str = "Recent practice";
pub const NO_SESSIONS: &str = "No practice yet. Use the tuner, metronome or drone for over a minute, or add practice by hand.";
pub const SOURCE_TUNER: &str = "Tuner";
pub const SOURCE_METRONOME: &str = "Metronome";
pub const SOURCE_DRONE: &str = "Drone";
pub const SOURCE_MANUAL: &str = "By hand";
pub const SOURCE_SCORE: &str = "Sheet music";
pub const TAB_LIBRARY: &str = "Library";
pub const LIBRARY_TITLE: &str = "Sheet music library";
pub const IMPORT: &str =
    "Add sheet music (MusicXML, MXL, PDF, PNG, JPEG) or a recording (MP3, M4A, WAV, FLAC, OGG)";
pub const IMPORTED: &str = "Added";
pub const SEARCH: &str = "Search title, composer, folder or tag";
pub const ALL_FOLDERS: &str = "All folders";
pub const NO_FOLDER: &str = "No folder";
pub const FOLDER: &str = "Folder";
pub const NEW_FOLDER: &str = "New folder name";
pub const ADD_FOLDER: &str = "Add folder";
pub const TAGS: &str = "Tags (comma between)";
pub const EDIT: &str = "Edit";
pub const DELETE: &str = "Delete";
pub const DELETE_LABEL: &str = "Delete this score from the library";
pub const OPEN_LABEL: &str = "Open";
pub const LIBRARY_EMPTY: &str = "Nothing here yet. Add a file above.";
pub const NOTHING_FOUND: &str = "Nothing matches your search.";
pub const SETLISTS: &str = "Setlists";
pub const NEW_SETLIST: &str = "New setlist name";
pub const ADD_SETLIST: &str = "Add setlist";
pub const ADD_TO_SETLIST: &str = "Add to setlist";
pub const REMOVE: &str = "Remove";
pub const REMOVE_LABEL: &str = "Remove from this setlist";
pub const BACK: &str = "Back to library";
pub const PDF_LOADING: &str = "Opening…";
pub const PDF_FAILED: &str = "This PDF could not be shown.";
pub const PAGES: &str = "page(s)";
pub const KIND_MUSICXML: &str = "MusicXML";
pub const KIND_MXL: &str = "MusicXML (zipped)";
pub const KIND_PDF: &str = "PDF";
pub const KIND_IMAGE: &str = "Photo";
pub const KIND_AUDIO: &str = "Recording";
pub const DELETE_SURE: &str = "Tap again to delete";
pub const PDF_CREDIT: &str = "PDFs shown with pdf.js (Apache-2.0)";

// Theory Quest (T1.13)
pub const TAB_QUEST: &str = "Quest";
pub const QUEST_TITLE: &str = "Theory Quest";
pub const XP: &str = "XP";
pub const BEST: &str = "best";
pub const LOCKED: &str = "Locked: pass the level before it";
pub const PLAY: &str = "Play";
pub const PLAY_LABEL: &str = "Play this level";
pub const REVIEW_DUE: &str = "Time to review";
pub const CERTIFICATE: &str = "Certificate: you finished";
pub const PLACEMENT: &str = "Already know some theory? Take the placement test";
pub const PLACEMENT_DONE: &str = "Placement done. You start in";
pub const READ_LESSON: &str = "Read the lesson";
pub const LESSON_SOON: &str = "The lesson for this level is not linked yet.";
pub const QUIT: &str = "Back to the map";
pub const NEXT: &str = "Next";
pub const RIGHT: &str = "Right!";
pub const WRONG: &str = "Not quite. The answer is";
pub const ROUND_DONE: &str = "Round finished";
pub const PASSED: &str = "Passed! Next level unlocked.";
pub const NOT_PASSED: &str = "Get 80% to pass. Try again!";
pub const NEW_BADGE: &str = "New badge";
pub const GAME_NOTE_CATCHER: &str = "Note Catcher";
pub const GAME_RHYTHM: &str = "Rhythm Runner";
pub const GAME_KEY_BUILDER: &str = "Key Builder";
pub const GAME_CIRCLE: &str = "Circle of Fifths";
pub const GAME_QUIZ: &str = "Quiz";
pub const GAME_EAR_GYM: &str = "Ear Gym";
pub const GAME_WORKSHOP: &str = "Composer's Workshop";
pub const Q_MINOR_SIGNATURE: &str = "Which minor key has this key signature?";
pub const Q_RELATIVE: &str = "Which minor key has the same key signature as";
pub const Q_INTERVAL: &str = "Which interval is this?";
pub const Q_CHORD: &str = "Which chord is this?";
pub const Q_INVERSION: &str = "Which position is this chord in? The lowest note is first.";
pub const Q_WHICH_CHORD: &str = "Which chord is";
pub const Q_WHICH_IS: &str = "Which scale is";
pub const Q_IN: &str = "in";
pub const Q_METER: &str = "How many beats do you feel in one bar of";
pub const Q_FASTEST: &str = "Which tempo word is the fastest?";
pub const Q_SLOWEST: &str = "Which tempo word is the slowest?";
pub const Q_CADENCE: &str = "Which cadence is this?";
pub const Q_MODE: &str = "Which mode is this?";
pub const Q_DOMINANT: &str = "Which dominant 7th chord leads to";
pub const Q_HEAR_INTERVAL: &str = "Listen. How far apart are the two notes?";
pub const Q_HEAR_CHORD: &str = "Listen. What kind of chord is it?";
pub const Q_HEAR_SCALE: &str = "Listen. Which scale is it?";
pub const Q_HEAR_MELODY: &str = "Listen. Which notes did you hear? The first note is";
pub const Q_HEAR_RHYTHM: &str = "Listen. Which rhythm is it?";
pub const Q_VOICES: &str = "Four voices sing two chords. What is wrong?";
pub const SCALE_NATURAL_MINOR: &str = "natural minor";
pub const SCALE_HARMONIC_MINOR: &str = "harmonic minor";
pub const SCALE_MELODIC_MINOR: &str = "melodic minor (going up)";
pub const PLAY_SOUND: &str = "▶ Play the sound";
pub const PLAY_SOUND_LABEL: &str = "Play the sound";
pub const VOICE: &str = "Voice";
pub const VOICE_CHORD: &str = "Chord";
pub const VOICE_RANGE: &str = "Can sing";
pub const Q_NOTE: &str = "What is this note?";
pub const Q_COUNT: &str = "How many beats (quarter notes) are in this bar?";
pub const Q_RHYTHM: &str = "Listen to one bar of clicks, then tap each note on the next bar.";
pub const Q_HALF_UP: &str = "What is a half step up from";
pub const Q_HALF_DOWN: &str = "What is a half step down from";
pub const Q_STEP: &str = "Half step or whole step?";
pub const Q_SCALE: &str = "Which is the major scale of";
pub const Q_SIGNATURE: &str = "Which major key has this key signature?";
pub const NO_SHARPS_FLATS: &str = "No sharps or flats";
pub const Q_CIRCLE_CW: &str = "Going clockwise (one more sharp), which key comes after";
pub const Q_CIRCLE_ACW: &str = "Going anticlockwise (one more flat), which key comes after";
pub const STAFF_LABEL: &str = "A note on the staff";
pub const TREBLE: &str = "Treble clef";
pub const BASS: &str = "Bass clef";
pub const CIRCLE_LABEL: &str = "Circle of fifths with the start key marked";
pub const START_RHYTHM: &str = "Start";
pub const TAP_NOTE: &str = "Tap";
pub const TAP_NOTE_LABEL: &str = "Tap on each note";
pub const LISTEN: &str = "Listen…";
pub const NOW_TAP: &str = "Now tap!";
pub const PERFECT: &str = "Perfect";
pub const GOOD: &str = "Good";
pub const EARLY: &str = "Early";
pub const LATE: &str = "Late";
pub const MISS: &str = "Missed";
pub const EXTRA_TAPS: &str = "extra tap(s)";
pub const LEN_EIGHTH: &str = "eighth";
pub const LEN_QUARTER: &str = "quarter";
pub const LEN_DOTTED_QUARTER: &str = "dotted quarter";
pub const LEN_HALF: &str = "half";
pub const LEN_DOTTED_HALF: &str = "dotted half";
pub const LEN_WHOLE: &str = "whole";
pub const BEATS_IN_BAR: &str = "beats in the bar";
pub const RHYTHM_WRONG: &str = "Not quite in time. Try the next one!";

// Settings and About (T1.14)
pub const SETTINGS_ABOUT: &str = "Settings and about";
pub const TEXT_SIZE: &str = "Text size";
pub const TEXT_NORMAL: &str = "Normal";
pub const TEXT_LARGE: &str = "Large";
pub const TEXT_LARGEST: &str = "Largest";
pub const COLOURS: &str = "Colours";
pub const LIGHT: &str = "Light";
pub const DARK: &str = "Dark";
pub const ABOUT: &str = "About MusicMate";
pub const VERSION: &str = "Version";
pub const CREDITS: &str =
    "MusicMate is built with these open-source parts. Thank you to their authors.";

// Scan pages (T2.4)
pub const SCAN_TITLE: &str = "Scan sheet music";
pub const SCAN_PICK: &str = "Take photos of the pages (or choose photos or a PDF)";
pub const SCAN_HINT: &str =
    "Hold the phone straight over the page, with the whole page inside the photo and good light.";
pub const PAGE: &str = "Page";
pub const PAGE_OK: &str = "Looks good";
pub const PAGE_PDF: &str = "PDF added";
pub const PHOTO_UNREADABLE: &str = "This is not a photo we can open.";
pub const PHOTO_SMALL: &str = "The photo is too small. Move closer or use a higher camera setting.";
pub const PHOTO_BLURRY: &str = "The photo is blurry. Hold still and tap the page to focus.";
pub const PHOTO_DARK: &str = "The photo is too dark. Find more light.";
pub const RETAKE: &str = "Remove and retake";
pub const CHECKING: &str = "Checking…";
pub const SCAN_BUTTON: &str = "Scan";
pub const SCAN_NOT_YET: &str =
    "Scanning needs the MusicMate server, which is not online yet. Nothing has been sent.";
pub const SCAN_FIX_FIRST: &str = "Retake the pages marked above first.";

// Score playback (T2.5)
pub const PLAY_SPEED: &str = "Speed";
pub const PLAY_FROM: &str = "Start at bar";
pub const PLAY_LOOP: &str = "Loop bars";
pub const PLAY_LOOP_TO: &str = "to bar";
pub const PLAY_COUNT_IN: &str = "Count in 4 beats";
pub const PLAY_MUTE: &str = "Mute";
pub const PLAY_SOLO: &str = "Solo";
pub const PLAY_SOLO_LABEL: &str = "Play only";
pub const PLAY_BAR: &str = "Bar";
pub const PLAY_COUNTING: &str = "Counting in...";
pub const PLAY_SOUND_NOTE: &str = "Playback uses a simple built-in sound.";

// Review mode (T2.6)
pub const REVIEW_HINT: &str =
    "Tap a note to change it. Then drag it up or down, or use the buttons.";
pub const REVIEW_LEFT: &str = "Bars to check";
pub const REVIEW_NEXT: &str = "Next bar to check";
pub const REVIEW_KEEP: &str = "Keep this bar";
pub const REVIEW_TOO_LONG: &str = "too many beats";
pub const REVIEW_TOO_SHORT: &str = "too few beats";
pub const REVIEW_UNDO: &str = "Undo";
pub const REVIEW_PHOTO: &str = "Compare with photo";
pub const REVIEW_NO_PHOTO: &str = "No photo";
pub const EDIT_UP: &str = "Up";
pub const EDIT_DOWN: &str = "Down";
pub const EDIT_SHARPER: &str = "Sharper";
pub const EDIT_FLATTER: &str = "Flatter";
pub const EDIT_LONGER: &str = "Longer";
pub const EDIT_SHORTER: &str = "Shorter";
pub const EDIT_DOT: &str = "Dot";
pub const EDIT_REPEAT: &str = "Add same note";
pub const EDIT_REMOVE: &str = "Remove";

// Touch editor (T3.2)
pub const REDO: &str = "Redo";
pub const EDIT_MORE: &str = "More changes";
pub const EDIT_THIS_NOTE: &str = "This note";
pub const EDIT_TO_REST: &str = "Make it a rest";
pub const EDIT_TO_NOTE: &str = "Make it a note";
pub const EDIT_TIE: &str = "Tie to next note";
pub const EDIT_SLUR: &str = "Slur";
pub const EDIT_SLUR_HINT: &str = "Now tap the last note of the slur.";
pub const EDIT_LOUDNESS: &str = "Loudness mark";
pub const EDIT_NONE: &str = "none";
pub const EDIT_LYRIC: &str = "Words to sing";
pub const EDIT_CHORD: &str = "Chord symbol";
pub const EDIT_CHORD_HINT: &str = "like F#m7; empty removes it";
pub const EDIT_SET: &str = "Set";
pub const EDIT_WHOLE: &str = "Whole score";
pub const EDIT_FROM_BAR: &str = "From bar";
pub const EDIT_TITLE: &str = "Title";
pub const EDIT_COMPOSER: &str = "Composer";
pub const EDIT_TEMPO: &str = "Tempo (quarter notes a minute)";
pub const EDIT_TIME: &str = "Time signature (like 3/4)";
pub const EDIT_NOT_READ: &str = "I can't read that. Check the example.";

// Transpose (T2.7)
pub const TRANSPOSE: &str = "Transpose";
pub const TRANSPOSE_HOW: &str = "How";
/// In the order the transpose panel handles them.
pub const TRANSPOSE_KINDS: [&str; 5] = [
    "For an instrument",
    "To a key",
    "By half steps (for a singer)",
    "By an interval",
    "All parts as they sound (concert pitch)",
];
pub const ALL_PARTS: &str = "All parts";
pub const PART: &str = "Part";
pub const KEY: &str = "Key";
pub const HALF_STEPS: &str = "Half steps (minus is lower)";
pub const INTERVAL: &str = "Interval";
pub const DIRECTION: &str = "Direction";
pub const OCTAVE: &str = "Octave";
pub const OCTAVES: [&str; 3] = ["One higher", "Same", "One lower"];
pub const TRANSPOSE_SAVE: &str = "Save as a new score";
pub const TRANSPOSED: &str = "Added to your library";
pub const UNPLAYABLE: &str = "Red notes are too low or too high for";

// Export (T2.8)
pub const EXPORT: &str = "Export";
pub const EXPORT_LABEL: &str = "Export as";
pub const EXPORT_PDF: &str = "PDF (print)";
pub const EXPORT_MUSICXML: &str = "MusicXML (MuseScore)";
pub const EXPORT_MXL: &str = "MXL (small MusicXML)";
pub const EXPORT_MIDI: &str = "MIDI";
pub const EXPORT_WAV: &str = "WAV (sound)";
pub const EXPORTING: &str = "Making the file...";
pub const EXPORTED: &str = "Saved in Downloads";
pub const OPEN_MUSESCORE: &str = "Open in MuseScore";
pub const NOT_OPENED: &str =
    "No app opened it. Install MuseScore, then open the file from Downloads.";

// Earlier versions (T3.3)
pub const VERSIONS: &str = "Earlier versions";
pub const VERSIONS_HINT: &str = "Each change is saved at once. Tap a time to bring back the score from just before that change. You can undo this.";
pub const VERSION_RESTORE: &str = "Bring back the score from";

// Listen & Write (T3.4)
pub const TAKE: &str = "Write down what I play";
pub const TAKE_HINT: &str =
    "Start right on the first beat. The app writes the notes as a score that you can fix.";
pub const TAKE_BEATS: &str = "Beats in a bar";
pub const TAKE_SPEED: &str = "Speed in beats a minute (leave empty if you don't know)";
pub const TAKE_TUNE: &str = "My tune";
pub const TAKE_RECORD: &str = "Record";
pub const TAKE_STOP: &str = "Stop and write";
pub const TAKE_RECORDING: &str = "Recording";
pub const TAKE_WRITING: &str = "Writing the notes...";
pub const TAKE_SAVED: &str = "Saved in the library";
pub const TAKE_AGAIN: &str = "Write the last recording again";
pub const TAKE_ASKED: &str = "Allow the microphone, then tap Record again.";
pub const TAKE_OPEN: &str = "Open";
pub const TAKE_WHAT: &str = "What you play";
pub const TAKE_KINDS: [&str; 3] = [
    "One note at a time",
    "Many notes (piano, guitar)",
    "Chord names",
];
pub const TAKE_KIND_HINTS: [&str; 3] = [
    "",
    "This makes a draft. Yellow notes are unsure: please check them. It takes longer to write.",
    "Play full chords in a steady beat. You get each chord's name and its notes, not the melody.",
];
/// Added to the title of the score.
pub const TAKE_KIND_TITLES: [&str; 3] = ["", "draft", "chords"];

// Slow-down player (T3.8).
pub const REC_OPENING: &str = "Opening the recording...";
pub const REC_PLACE: &str = "Place in the recording";
pub const REC_PITCH: &str = "Pitch";
pub const REC_AS_RECORDED: &str = "as recorded";
pub const REC_SEMITONES: &str = "half steps";
pub const REC_LOWER: &str = "One half step lower";
pub const REC_HIGHER: &str = "One half step higher";
pub const REC_LOOP_START: &str = "Loop starts here";
pub const REC_LOOP_END: &str = "Loop ends here";
pub const REC_NO_LOOP: &str = "No loop";
pub const REC_LOOPING: &str = "Repeating";
pub const REC_LOOP_FROM: &str = "The loop starts at";
pub const REC_LOOP_NEXT: &str = "Now go to its end and tap \"Loop ends here\".";
pub const REC_MARK: &str = "Mark this place";
pub const REC_GO: &str = "Go to";

// Fingering charts (T4.3)
pub const FINGERING: &str = "Fingering";
pub const FINGERING_CHART: &str = "Fingering chart";
pub const FINGERING_TAP: &str = "Tap a note to see how to play it.";
pub const FINGERING_OUT: &str = "This note is outside the instrument's range.";
pub const FINGERING_SOUNDS: &str = "sounds";
pub const FINGERING_CHECK: &str =
    "These charts have not been checked by a teacher yet. If one looks wrong, trust your teacher.";
pub const STRING: &str = "string";
pub const FRET: &str = "fret";
pub const FINGER: &str = "finger";
pub const HALF_STEPS_UP: &str = "half steps up";
pub const OR: &str = "or";

// Sight-reading and the practice recorder (T4.4, T4.5)
pub const SIGHT: &str = "Sight-reading exercise";
pub const SIGHT_LEVEL: &str = "Level";
pub const SIGHT_NEW: &str = "New exercise";
pub const CHECK: &str = "Check my playing";
pub const CHECK_HINT: &str =
    "You hear one bar of beeps, then play. Play one note at a time, near the microphone.";
pub const CHECK_START: &str = "Record and check";
pub const CHECK_STOP: &str = "Stop";
pub const CHECK_PLAY_NOW: &str = "Play now! Press Stop when you are done.";
pub const CHECK_BUSY: &str = "Checking your playing...";
pub const CHECK_LISTEN: &str = "Hear my recording";
pub const CHECK_GOOD: &str = "notes were good";
pub const CHECK_SPEED: &str = "Your speed";
pub const CHECK_TUNING: &str = "Your tuning";
pub const CHECK_EXTRA: &str = "Extra notes";
pub const CHECK_MISSED: &str = "not heard";
pub const CHECK_HEARD: &str = "I heard";
pub const CHECK_HIGH: &str = "cents too high";
pub const CHECK_LOW: &str = "cents too low";
pub const CHECK_GRAPH: &str = "Graph of your tuning, note by note; the list below says the same";
pub const CHECK_LEGEND: &str = "Higher dots are sharper, lower dots are flatter; the green band is in tune. A ring means early or late, a cross means wrong or not heard. The numbers below are bars. The same notes are red in the music.";

// Full screen pages (T4.6)
pub const PAGES_OPEN: &str = "Full screen pages (for a page pedal)";
pub const PAGES_TITLE: &str = "Pages. Turn with a pedal, the arrow keys or a tap.";
pub const PAGE_NEXT: &str = "Next page";
pub const PAGE_BACK: &str = "Page before";
pub const CLOSE: &str = "Close";

// Rhythm trainer, chord and scale dictionary (T4.7)
pub const RHYTHM: &str = "Rhythm trainer";
pub const RHYTHM_HINT: &str = "Press Start, listen to one bar of clicks, then tap every note. Use the phone's speaker or a cable: Bluetooth sound comes too late.";
pub const RHYTHM_GOOD: &str = "notes in time";
pub const RHYTHM_NOTE: &str = "note";
pub const DICTIONARY: &str = "Chord and scale dictionary";
pub const DICTIONARY_ROOT: &str = "Root note";
pub const DICTIONARY_KIND: &str = "Scale or chord";
pub const DICTIONARY_SCALE: &str = "Scale";
pub const DICTIONARY_CHORD: &str = "Chord";
pub const DICTIONARY_NOTES: &str = "Notes";
pub const DICTIONARY_STEPS: &str = "Steps";
pub const DICTIONARY_HINT: &str =
    "Steps are counted in the major scale of the root: b3 is the third note, a half step lower.";
