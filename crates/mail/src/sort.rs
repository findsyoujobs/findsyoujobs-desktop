use std::sync::LazyLock;

use findsyoujobs_sources::words::fold;
use regex::Regex;
use time::{Date, Duration, Month, OffsetDateTime};
use url::Url;

use crate::message::{Mail, pattern};

/// What a mail about an application says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It holds a code or a link that finishes an application or an account.
    Verification,
    /// The employer has the application.
    Confirmation,
    Interview,
    /// A coding test, or another task to do at home.
    Assessment,
    Rejection,
    Offer,
    /// No rule can tell, or 2 rules disagree.
    Unknown,
}

/// What the app takes from a mail. It keeps nothing else of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sorted {
    pub kind: Kind,
    pub code: Option<String>,
    pub link: Option<Url>,
    /// The last day of an assessment, such as `2026-12-23`.
    pub due_on: Option<String>,
}

/// The phrases of each kind, in the 13 languages of the app.
const PHRASES: &[(Kind, &[&str])] = &[
    (
        Kind::Verification,
        &[
            "verification code",
            "security code",
            "one-time code",
            "one-time password",
            "one time passcode",
            "confirmation code",
            "access code",
            "login code",
            "verify your email",
            "verify your account",
            "verify your candidate account",
            "confirm your email",
            "confirm your account",
            "activate your account",
            "bestätigungscode",
            "sicherheitscode",
            "bestätigen sie ihre e-mail",
            "code de vérification",
            "code de sécurité",
            "confirmez votre adresse",
            "código de verificación",
            "código de seguridad",
            "verifica tu correo",
            "confirma tu correo",
            "codice di verifica",
            "conferma il tuo indirizzo",
            "verificatiecode",
            "bevestig je e-mail",
            "bevestig uw e-mail",
            "kod weryfikacyjny",
            "potwierdź swój adres",
            "código de verificação",
            "confirme seu e-mail",
            "confirme o seu e-mail",
            "код подтверждения",
            "подтвердите адрес",
            "सत्यापन कोड",
            "確認コード",
            "認証コード",
            "验证码",
            "رمز التحقق",
        ],
    ),
    (
        Kind::Confirmation,
        &[
            "received your application",
            "application has been received",
            "application was received",
            "application received",
            "thank you for applying",
            "thanks for applying",
            "thank you for your application",
            "thanks for your application",
            "successfully applied",
            "application has been submitted",
            "application was submitted",
            "application submitted",
            "thank you for submitting your application",
            "bewerbung erhalten",
            "bewerbung ist bei uns eingegangen",
            "eingang ihrer bewerbung",
            "eingang deiner bewerbung",
            "danke für ihre bewerbung",
            "dank für ihre bewerbung",
            "dank für deine bewerbung",
            "danke für deine bewerbung",
            "bien reçu votre candidature",
            "avons reçu votre candidature",
            "merci pour votre candidature",
            "merci d'avoir postulé",
            "hemos recibido tu candidatura",
            "hemos recibido su candidatura",
            "hemos recibido tu solicitud",
            "hemos recibido su solicitud",
            "gracias por postularte",
            "gracias por tu candidatura",
            "gracias por solicitar",
            "abbiamo ricevuto la tua candidatura",
            "abbiamo ricevuto la sua candidatura",
            "grazie per la tua candidatura",
            "grazie per esserti candidato",
            "je sollicitatie ontvangen",
            "uw sollicitatie ontvangen",
            "bedankt voor je sollicitatie",
            "bedankt voor uw sollicitatie",
            "otrzymaliśmy twoją aplikację",
            "otrzymaliśmy twoje zgłoszenie",
            "dziękujemy za przesłanie aplikacji",
            "dziękujemy za aplikację",
            "recebemos sua candidatura",
            "recebemos a sua candidatura",
            "obrigado por se candidatar",
            "agradecemos a sua candidatura",
            "мы получили ваш отклик",
            "спасибо за отклик",
            "мы получили вашу заявку",
            "आपका आवेदन प्राप्त",
            "आवेदन करने के लिए धन्यवाद",
            "ご応募ありがとうございます",
            "ご応募いただきありがとうございます",
            "応募を受け付けました",
            "感谢您的申请",
            "已收到您的申请",
            "我们已收到您的申请",
            "感谢您申请",
            "شكرا لتقديمك",
            "لقد استلمنا طلبك",
            "تم استلام طلبك",
        ],
    ),
    (
        Kind::Interview,
        &[
            "invite you to interview",
            "invite you to an interview",
            "invite you for an interview",
            "invite you to a phone",
            "invite you to a call",
            "invite you to a video",
            "interview invitation",
            "invitation to interview",
            "schedule an interview",
            "schedule your interview",
            "schedule a call",
            "schedule a phone",
            "schedule a video",
            "schedule an intro",
            "schedule time to",
            "schedule a time",
            "book a time",
            "pick a time",
            "choose a time",
            "interview is confirmed",
            "interview has been scheduled",
            "interview is scheduled",
            "like to interview you",
            "love to interview you",
            "like to speak with you",
            "love to speak with you",
            "like to set up a call",
            "love to set up a call",
            "offer you an interview",
            "offer you a first interview",
            "einladung zum vorstellungsgespräch",
            "einladung zum interview",
            "zu einem vorstellungsgespräch einladen",
            "zu einem gespräch einladen",
            "zum vorstellungsgespräch einladen",
            "zum interview einladen",
            "invitation à un entretien",
            "vous inviter à un entretien",
            "planifier un entretien",
            "convenir d'un entretien",
            "invitarte a una entrevista",
            "invitarle a una entrevista",
            "programar una entrevista",
            "agendar una entrevista",
            "invitarti a un colloquio",
            "invitarla a un colloquio",
            "fissare un colloquio",
            "uitnodigen voor een gesprek",
            "uitnodiging voor een gesprek",
            "uitnodigen voor een sollicitatiegesprek",
            "zaprosić na rozmowę",
            "zaproszenie na rozmowę",
            "convidar você para uma entrevista",
            "convidá-lo para uma entrevista",
            "agendar uma entrevista",
            "пригласить вас на собеседование",
            "приглашаем вас на собеседование",
            "приглашение на собеседование",
            "साक्षात्कार के लिए आमंत्रित",
            "面接のご案内",
            "面接にお越し",
            "面接の日程",
            "邀请您参加面试",
            "面试邀请",
            "دعوتك لإجراء مقابلة",
            "دعوة لمقابلة",
        ],
    ),
    (
        Kind::Assessment,
        &[
            "coding test",
            "coding challenge",
            "coding assessment",
            "technical assessment",
            "online assessment",
            "take-home",
            "take home assignment",
            "take home test",
            "skills assessment",
            "technical test",
            "programmieraufgabe",
            "online-test",
            "test technique",
            "exercice technique",
            "prueba técnica",
            "prueba de código",
            "prova tecnica",
            "test tecnico",
            "technische opdracht",
            "zadanie rekrutacyjne",
            "teste técnico",
            "тестовое задание",
            "कोडिंग परीक्षा",
            "コーディングテスト",
            "技術課題",
            "在线测评",
            "笔试",
            "اختبار تقني",
        ],
    ),
    (
        Kind::Rejection,
        &[
            "not moving forward",
            "not be moving forward",
            "not to move forward",
            "not move forward",
            "not be proceeding",
            "not to proceed",
            "not proceed",
            "not proceeding",
            "not be progressing",
            "not to progress",
            "not progressing",
            "unable to move forward",
            "move forward with other",
            "moving forward with other",
            "move forward with another",
            "moving forward with another",
            "proceed with other",
            "proceeding with other",
            "proceed with another",
            "pursue other candidates",
            "pursuing other candidates",
            "candidates who more closely",
            "candidates whose experience more closely",
            "regret to inform",
            "not been selected",
            "were not selected",
            "was not selected",
            "not been successful",
            "been unsuccessful",
            "was unsuccessful",
            "position has been filled",
            "role has been filled",
            "position has now been filled",
            "no longer being considered",
            "no longer under consideration",
            "decided to go with another",
            "unable to offer you the",
            "unable to offer you a position",
            "unable to offer you a role",
            "leider mitteilen, dass",
            "leider müssen wir ihnen",
            "leider müssen wir dir",
            "leider nicht berücksichtigen",
            "nicht weiter berücksichtigen",
            "für andere bewerber entschieden",
            "für einen anderen kandidaten",
            "für andere kandidaten",
            "eine absage",
            "ne pas donner suite",
            "ne pouvons donner suite",
            "pas été retenue",
            "n'a pas été retenu",
            "sommes au regret",
            "no continuar con tu candidatura",
            "no continuar con su candidatura",
            "no has sido seleccionad",
            "no ha sido seleccionad",
            "continuar con otros candidatos",
            "avanzar con otros candidatos",
            "lamentamos informarte",
            "lamentamos informarle",
            "siamo spiacenti di informar",
            "non proseguire con la tua",
            "non è stata selezionata",
            "proseguire con altri candidati",
            "niet verder te gaan met",
            "helaas niet geselecteerd",
            "verder te gaan met andere kandidaten",
            "helaas moeten wij",
            "nie zdecydowaliśmy się",
            "zdecydowaliśmy się na innego",
            "z przykrością informujemy",
            "não seguir com",
            "não foi selecionad",
            "seguir com outros candidatos",
            "lamentamos informar",
            "к сожалению, мы не готовы",
            "мы решили продолжить с другими",
            "вынуждены отказать",
            "आगे नहीं बढ़ा",
            "चयन नहीं हुआ",
            "見送らせていただく",
            "お見送り",
            "不採用",
            "ご期待に沿えない",
            "遗憾地通知您",
            "未能通过",
            "暂不匹配",
            "نأسف لإبلاغك",
            "لم يتم اختيارك",
        ],
    ),
    (
        Kind::Offer,
        &[
            "your offer letter",
            "attached offer letter",
            "offer of employment",
            "extend an offer",
            "extend you an offer",
            "extending an offer",
            "pleased to offer you",
            "happy to offer you",
            "delighted to offer you",
            "excited to offer you",
            "thrilled to offer you",
            "freuen uns, ihnen die stelle",
            "freuen uns, dir die stelle",
            "promesse d'embauche",
            "plaisir de vous proposer le poste",
            "nos complace ofrecerte",
            "nos complace ofrecerle",
            "lieti di offrirti",
            "lieti di offrirle",
            "bieden je graag de functie",
            "przyjemność zaoferować",
            "prazer em oferecer",
            "рады предложить вам",
            "नौकरी की पेशकश",
            "内定",
            "录用通知",
            "يسعدنا أن نعرض عليك",
        ],
    ),
];

/// A sentence with 1 of these before the phrase tells what may happen, or what happens to others.
const IF: &[&str] = &[
    "if",
    "should you",
    "should we",
    "should your",
    "whether",
    "unless",
    "in case",
    "in the event",
    "once we",
    "once you",
    "once your",
    "when we",
    "may be",
    "may also",
    "may invite",
    "may contact",
    "may ask",
    "might",
    "will review",
    "will reach out",
    "will be reaching out",
    "will contact",
    "will be in touch",
    "will get in touch",
    "will then",
    "'ll reach out",
    "'ll be in touch",
    "typically",
    "usually",
    "our process",
    "candidates who have",
    "applicants who",
    "those who",
    "selected candidates",
    "shortlisted candidates",
    "sollten",
    "sollte",
    "wenn",
    "falls",
    "si",
    "en caso",
    "se",
    "caso",
    "indien",
    "jeśli",
    "jeżeli",
    "если",
    "в случае",
    "यदि",
    "अगर",
    "もし",
    "場合",
    "如果",
    "إذا",
];

/// A test is a next step only when the sentence also asks for it.
const ASKS: &[&str] = &[
    "invite",
    "invited",
    "invitation",
    "complete",
    "take",
    "start",
    "submit",
    "due",
    "deadline",
    "einladen",
    "eingeladen",
    "einladung",
    "bearbeiten",
    "compléter",
    "réaliser",
    "invitons",
    "completar",
    "realizar",
    "invitamos",
    "completare",
    "invitiamo",
    "voltooien",
    "uitnodigen",
    "wykonać",
    "zapraszamy",
    "convidamos",
    "выполнить",
    "приглашаем",
    "पूरा",
    "आमंत्रित",
    "受験",
    "ご案内",
    "完成",
    "邀请",
    "إكمال",
    "ندعوك",
];

/// An offer is of a job, and not of a discount.
const JOB: &[&str] = &[
    "role",
    "position",
    "job",
    "employment",
    "salary",
    "offer letter",
    "join",
    "stelle",
    "embauche",
    "poste",
    "puesto",
    "posición",
    "posizione",
    "ruolo",
    "functie",
    "stanowisko",
    "vaga",
    "cargo",
    "должность",
    "नौकरी",
    "内定",
    "录用",
    "وظيفة",
];

/// A sentence with 1 of these is no rejection: "we can not proceed until you confirm your email".
const UNTIL: &[&str] = &["until", "without", "bis sie", "tant que", "hasta que"];

/// A sentence with 1 of these calls an interview off, so it is no invite.
const OFF: &[&str] = &[
    "cancelled",
    "canceled",
    "cancel your",
    "abgesagt",
    "annulé",
    "cancelada",
];

/// 1 of these before the phrase turns an invite, a test or an offer into its opposite.
const NOT: &[&str] = &[
    "not",
    "unable",
    "no longer",
    "nicht",
    "kein",
    "leider",
    "pas",
    "no",
    "non",
    "niet",
    "nie",
    "nao",
    "не",
];

struct Rules {
    phrases: Vec<(Kind, Vec<String>)>,
    conditions: Vec<String>,
    asks: Vec<String>,
    job: Vec<String>,
    not: Vec<String>,
    until: Vec<String>,
    off: Vec<String>,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let plain = |words: &[&str]| words.iter().map(|word| plain(word)).collect::<Vec<_>>();
    Rules {
        phrases: PHRASES
            .iter()
            .map(|(kind, words)| (*kind, plain(words)))
            .collect(),
        conditions: plain(IF),
        asks: plain(ASKS),
        job: plain(JOB),
        not: plain(NOT),
        until: plain(UNTIL),
        off: plain(OFF),
    }
});

pub(crate) static SENTENCE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"[.!?]+\s+|[。！？]|\n\s*\n"));
static CODE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(?:verification|security|one[- ]time|confirmation|access|login)\s+(?:code|password|passcode)|code\b|код|コード|验证码|कोड|رمز|código|codice|kod\b",
    )
});
static CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9]{5,10}"));
static VERIFY_LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)verif|confirm|activat|validat|magic|passwordless|one-?time"));
static MONTH_DAY: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+(\d{1,2})(?:st|nd|rd|th)?(?:,?\s+(\d{4}))?\b",
    )
});
static DAY_MONTH: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(\d{1,2})(?:st|nd|rd|th)?\s+(?:of\s+)?(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?(?:,?\s+(\d{4}))?\b",
    )
});
static ISO: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(\d{4})-(\d{2})-(\d{2})\b"));
static DAYS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)\b(?:within|in|have)\s+(?:the\s+next\s+)?(\d{1,2})\s+(?:calendar\s+)?days\b")
});
static DUE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)\b(?:by|due|before|until|deadline|expires?|within|have|no later than)\b")
});

fn plain(text: &str) -> String {
    fold(&text.replace(['\u{2019}', '\u{2018}'], "'"))
}

/// Where `text` holds `phrase` as whole words. A script with no spaces has no word to break.
fn find(text: &str, phrase: &str) -> Option<usize> {
    let joins =
        |letter: char| letter.is_ascii_alphanumeric() || ('\u{400}'..='\u{4ff}').contains(&letter);
    text.match_indices(phrase).map(|(at, _)| at).find(|at| {
        let before = text[..*at].chars().next_back();
        let is_stem = phrase.ends_with("seleccionad")
            || phrase.ends_with("selecionad")
            || phrase.ends_with("informar");
        let after = text[at + phrase.len()..].chars().next();
        let ends = phrase.chars().next_back();
        !(before.is_some_and(joins) && phrase.starts_with(joins))
            && (is_stem || !(after.is_some_and(joins) && ends.is_some_and(joins)))
    })
}

/// Whether the mail's subject may be about an application, so the app reads the text of a mail
/// whose sender it does not know.
pub fn is_about_applying(subject: &str) -> bool {
    let subject = plain(subject);
    let replies = RULES
        .phrases
        .iter()
        .filter(|(kind, _)| *kind != Kind::Verification);
    let mut words = replies.flat_map(|(_, phrases)| phrases);
    words.any(|phrase| find(&subject, phrase).is_some())
        || [
            "your application",
            "your candidacy",
            "interview",
            "bewerbung",
            "candidature",
            "candidatura",
            "sollicitatie",
            "応募",
            "面接",
            "面试",
        ]
        .iter()
        .any(|word| subject.contains(word))
}

/// What a mail that arrived at `received_at`, in milliseconds since 1970, says.
pub fn sort(mail: &Mail, received_at: i64) -> Sorted {
    let whole = format!("{}\n\n{}", mail.headers.subject, mail.text);
    let sentences: Vec<&str> = SENTENCE.split(&whole).collect();
    let says = |kind: Kind| {
        sentences
            .iter()
            .any(|sentence| is_said(kind, &plain(sentence)))
    };
    let replies = [
        Kind::Rejection,
        Kind::Offer,
        Kind::Assessment,
        Kind::Interview,
    ];
    let replies = replies.map(|kind| (kind, says(kind)));
    let mut said = replies
        .iter()
        .filter(|(_, is_said)| *is_said)
        .map(|(kind, _)| *kind);
    let (code, link) = if says(Kind::Verification) {
        (code(&whole), verify_link(&mail.links))
    } else {
        (None, None)
    };
    let kind = match (said.next(), said.next()) {
        (Some(Kind::Assessment), Some(Kind::Interview)) => Kind::Assessment,
        (Some(_), Some(_)) => Kind::Unknown,
        (Some(kind), None) => kind,
        (None, _) if code.is_some() || link.is_some() => Kind::Verification,
        (None, _) if says(Kind::Confirmation) => Kind::Confirmation,
        (None, _) => Kind::Unknown,
    };
    let holds = kind == Kind::Verification;
    Sorted {
        kind,
        link: link.filter(|_| holds && code.is_none()),
        code: code.filter(|_| holds),
        due_on: (kind == Kind::Assessment)
            .then(|| due_on(&sentences, received_at))
            .flatten(),
    }
}

/// The last day of the task that `mail` asks for.
pub fn due(mail: &Mail, received_at: i64) -> Option<String> {
    due_on(&SENTENCE.split(&mail.text).collect::<Vec<_>>(), received_at)
}

fn is_said(kind: Kind, sentence: &str) -> bool {
    let has = |words: &[String]| words.iter().any(|word| find(sentence, word).is_some());
    let is_off = match kind {
        Kind::Rejection => has(&RULES.until),
        Kind::Interview => has(&RULES.off),
        Kind::Assessment => !has(&RULES.asks),
        Kind::Offer => {
            !has(&RULES.job)
                || is_said(Kind::Interview, sentence)
                || is_said(Kind::Rejection, sentence)
        }
        _ => false,
    };
    let phrases = RULES.phrases.iter().filter(|(of, _)| *of == kind);
    let mut found = phrases
        .flat_map(|(_, phrases)| phrases)
        .filter_map(|phrase| find(sentence, phrase));
    !is_off
        && found.any(|at| {
            let holds = |words: &[String]| {
                words
                    .iter()
                    .any(|word| find(&sentence[..at], word).is_some())
            };
            let is_news = matches!(kind, Kind::Interview | Kind::Assessment | Kind::Offer);
            !holds(&RULES.conditions) && !(is_news && holds(&RULES.not))
        })
}

fn code(text: &str) -> Option<String> {
    let near = CODE_WORD.find_iter(text).flat_map(|word| {
        let after = text[word.end()..].char_indices().nth(200);
        let after = after.map_or(text.len(), |(at, _)| word.end() + at);
        let before = text[..word.start()].char_indices().rev().nth(60);
        let before = before.map_or(0, |(at, _)| at);
        [word.end()..after, before..word.start()]
    });
    near.flat_map(|range| {
        CODE.find_iter(&text[range.clone()])
            .map(move |found| (range.start + found.start(), found.as_str()))
    })
    .find(|(at, found)| is_code(found) && stands_alone(text, *at, found.len()))
    .map(|(_, found)| found.to_owned())
}

/// 6 to 8 digits, or 6 to 10 letters and digits that spell no word.
fn is_code(word: &str) -> bool {
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let has = |is: fn(&char) -> bool| word.chars().skip(1).any(|letter| is(&letter));
    let is_mixed = has(char::is_ascii_uppercase) && has(char::is_ascii_lowercase);
    match digits {
        0 => word.len() == 8 && is_mixed,
        _ if digits == word.len() => (6..=8).contains(&digits),
        _ => word.len() >= 6,
    }
}

fn stands_alone(text: &str, at: usize, length: usize) -> bool {
    let joins = |letter: char| letter.is_alphanumeric() || "-_/=#@+&%".contains(letter);
    let mut after = text[at + length..].chars();
    let ends = match after.next() {
        Some('.' | ':') => !after.next().is_some_and(joins),
        next => !next.is_some_and(|letter| letter.is_ascii() && joins(letter)),
    };
    let before = text[..at].chars().next_back();
    ends && !before.is_some_and(|letter| letter.is_ascii() && (joins(letter) || letter == '.'))
}

fn verify_link(links: &[Url]) -> Option<Url> {
    let says = |url: &&Url| {
        VERIFY_LINK.is_match(url.path())
            || url.query().is_some_and(|query| VERIFY_LINK.is_match(query))
    };
    links.iter().find(says).cloned()
}

fn due_on(sentences: &[&str], received_at: i64) -> Option<String> {
    let received = OffsetDateTime::from_unix_timestamp(received_at.div_euclid(1_000))
        .ok()?
        .date();
    let mut days = sentences
        .iter()
        .filter(|sentence| DUE.is_match(sentence))
        .filter_map(|sentence| day(sentence, received));
    days.find(|day| *day >= received).map(|day| day.to_string())
}

fn day(sentence: &str, received: Date) -> Option<Date> {
    if let Some(found) = ISO.captures(sentence) {
        let month = Month::try_from(found[2].parse::<u8>().ok()?).ok()?;
        return Date::from_calendar_date(found[1].parse().ok()?, month, found[3].parse().ok()?)
            .ok();
    }
    let month_day = MONTH_DAY.captures(sentence).map(|found| {
        (
            month(&found[1]),
            found[2].to_owned(),
            found.get(3).map(|year| year.as_str().to_owned()),
        )
    });
    let day_month = || {
        DAY_MONTH.captures(sentence).map(|found| {
            (
                month(&found[2]),
                found[1].to_owned(),
                found.get(3).map(|year| year.as_str().to_owned()),
            )
        })
    };
    if let Some((month, day, year)) = month_day.or_else(day_month) {
        let day = day.parse().ok()?;
        if let Some(year) = year {
            return Date::from_calendar_date(year.parse().ok()?, month?, day).ok();
        }
        let this_year = Date::from_calendar_date(received.year(), month?, day).ok()?;
        return if this_year < received {
            Date::from_calendar_date(received.year() + 1, month?, day).ok()
        } else {
            Some(this_year)
        };
    }
    let days = DAYS.captures(sentence)?[1].parse().ok()?;
    received.checked_add(Duration::days(days))
}

fn month(name: &str) -> Option<Month> {
    let names = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let at = names
        .iter()
        .position(|month| name.eq_ignore_ascii_case(month))?;
    Month::try_from(at as u8 + 1).ok()
}
