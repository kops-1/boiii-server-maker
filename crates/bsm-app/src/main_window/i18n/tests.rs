use super::*;

fn rows() -> impl Iterator<Item = Row> {
    TABLES.iter().copied().flatten().copied()
}

/// How often each kind of placeholder stands in a text.
fn placeholders(text: &str) -> usize {
    ["{}", "{t}", "{-}", "{n}"].iter().map(|mark| text.matches(mark).count()).sum()
}

#[test]
fn english_passes_through_and_arabic_is_looked_up() {
    let _turn = in_language("en");
    assert_eq!(tl("Password"), "Password");
    assert_eq!(tlf("Round {}", &["5"]), "Round 5");
    set_language("ar");
    assert_eq!(tl("Password"), "كلمة المرور");
    assert_eq!(tlf("Round {}", &["5"]), "الجولة 5");
    assert_eq!(tl("no such text"), "no such text");
    assert!(t("Password").contains(shape::is_rtl));
}

#[test]
fn no_english_text_is_translated_twice() {
    let mut seen = std::collections::HashSet::new();
    let twice: Vec<&str> = rows().map(|(en, _)| en).filter(|en| !seen.insert(*en)).collect();
    assert!(twice.is_empty(), "only one of them would be shown: {twice:#?}");
}

#[test]
fn every_translation_keeps_its_placeholders() {
    for (en, ar) in rows() {
        let forms: Vec<&str> = ar.split('¦').collect();
        assert!([1, 5].contains(&forms.len()), "one form for all numbers, or five: {en}");
        for form in &forms {
            let (wanted, there) = (placeholders(en), placeholders(form));
            // "One player" and "two players" have no number in them.
            let fits = there == wanted || (forms.len() == 5 && there + 1 == wanted);
            assert!(fits && form.contains("{n}") <= (forms.len() == 5), "{en}: {form}");
        }
        assert!(forms.len() == 1 || forms[2..].iter().all(|form| form.contains("{n}")), "{en}");
    }
}

#[test]
fn a_number_has_the_right_word_beside_it() {
    let _turn = in_language("ar");
    let players = |n: &str| tlf("{} players", &[n]);
    assert_eq!(players("1"), "لاعب واحد");
    assert_eq!(players("2"), "لاعبان");
    assert_eq!(players("3"), "3 لاعبين");
    assert_eq!(players("10"), "10 لاعبين");
    assert_eq!(players("11"), "11 لاعبًا");
    assert_eq!(players("99"), "99 لاعبًا");
    assert_eq!(players("100"), "100 لاعب");
    assert_eq!(players("103"), "103 لاعبين");
    assert_eq!(players("0"), "0 لاعب");
}

#[test]
fn a_text_that_was_put_together_is_found() {
    let _turn = in_language("ar");
    let shown = |en: &str| tl(en).replace([shape::OPEN, shape::CLOSE], "");
    assert_eq!(shown("Your public address is 203.0.113.7."), "عنوانك العام هو 203.0.113.7.");
    // A value that is a text itself.
    assert_eq!(
        shown("The server crashed while the mod menu was running. The Log page has the details."),
        "تعطّل السيرفر أثناء عمل قائمة المود. تجد التفاصيل في صفحة السجل."
    );
    // A list, with a name in it.
    assert_eq!(shown("On: zombie counter, box for 10 points"), "مفعّل: عدّاد الزومبي، الصندوق بسعر 10 نقاط");
    // Few words of a row are no sign that a text was made from it.
    let path = r"C:\Steam\Call of Duty Black Ops III";
    assert_eq!(shown(path), path);
    assert_eq!(shown("(a name, and another)"), "(a name, and another)");
    // Line by line, with what stands in front of a line.
    assert_eq!(
        shown("Good to know:\n- Players can see your public internet address.\n"),
        "من المفيد أن تعرف:\n- يستطيع اللاعبون رؤية عنوانك العام على الإنترنت.\n"
    );
    // Two sentences from two places.
    let two =
        format!("{} {}", "The server is not running.", "That happens by itself when nobody is playing.");
    assert_eq!(shown(&two), "السيرفر لا يعمل. يحدث ذلك تلقائيًا عندما لا يلعب أحد.");
}

#[test]
fn a_name_is_never_translated() {
    let _turn = in_language("ar");
    assert_ne!(tl("Ghost"), "Ghost", "a style of the on-screen info has this name");
    assert_eq!(tl(&name("Ghost")), name("Ghost"));
    assert!(tlf("Remove {}?", &["Ghost"]).contains("Ghost"));
    assert!(tl("Ghost is not in the game any more.").contains("Ghost"));
}

/// The names of buttons and pages that other texts speak of.
const NAMED: [&str; 14] = [
    "Go public",
    "Start server",
    "Stop server",
    "Copy invite",
    "Check network",
    "Repair files",
    "Use it again",
    "Install through Steam",
    "Download with steamcmd",
    "Automatic folders",
    "Copy a message for friends",
    "Invite my BOIII friends",
    "Save now",
    "Room for",
];

#[test]
fn a_hint_calls_a_button_by_the_words_on_it() {
    let table = table();
    for (en, ar) in rows() {
        for button in NAMED.into_iter().filter(|button| en.contains(&format!("\"{button}\""))) {
            assert!(ar.contains(&format!("\"{}\"", table[button])), "{button} in: {en}\n{ar}");
        }
    }
}

#[test]
fn one_thing_has_one_word() {
    // Other words for what the list at the top of `i18n` names.
    const OTHER_WORDS: [&str; 26] = [
        "خادم",
        "الخوادم",
        "ماب",
        "المابات",
        "موجّه",
        "الموجه",
        "امتياز",
        "مزايا",
        "ميزة",
        "سلوت",
        "بورت",
        "فايروول",
        "جدار النار",
        "كلمة السر",
        "الباسورد",
        "رستارت",
        "وحدة التحكم",
        "ورشة العمل",
        "مسبق",
        "موزّع",
        "روم",
        "الحين",
        "لين",
        "وش",
        "عشان",
        "أبغى",
    ];
    for (en, ar) in rows() {
        for word in ar
            .replace("ذلك الحين", "")
            .split(|c: char| !c.is_alphanumeric() && !('\u{064B}'..='\u{0652}').contains(&c))
        {
            let bare = word.trim_start_matches("ال");
            let other = OTHER_WORDS.iter().any(|other| word == *other || bare == *other);
            assert!(!other, "\"{word}\" in the Arabic of: {en}");
        }
        assert!(
            !ar.replace("ـ ", " ").contains('ـ') && !ar.contains("! ") && !ar.ends_with('!'),
            "no exclamation marks, no stretched letters: {ar}"
        );
    }
}
