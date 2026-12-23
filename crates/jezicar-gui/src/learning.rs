//! Stranica Učenje.

use crate::{app::*, *};
use jezicar_core::learning::{check_answer, today, Answer, Card, Course};
use slint::ComponentHandle;
use std::collections::VecDeque;

pub struct State {
    course: Course,
    /// Kartice koje su ostale u tekućoj vežbi.
    queue: VecDeque<usize>,
    done: usize,
}

impl State {
    pub fn new(course: Course) -> Self {
        Self { course, queue: VecDeque::new(), done: 0 }
    }
}

fn lesson() -> usize {
    ui().global::<Learning>().get_current().max(0) as usize
}

pub fn connect(window: &AppWindow) {
    let l = window.global::<Learning>();
    l.on_refresh(refresh);
    l.on_add_lesson(|| {
        let ui = ui();
        let l = ui.global::<Learning>();
        let (name, language) = (l.get_lesson_name(), l.get_lesson_language());
        if report(with(|a| a.learning.course.add_lesson(&name, &language))) {
            l.set_lesson_name("".into());
            show_lessons();
            l.set_current(with(|a| a.learning.course.lessons.len() as i32 - 1));
            refresh();
            status(Tone::Good, format!("Napravljena je lekcija „{name}”."));
        }
    });
    l.on_remove_lesson(|| {
        let i = lesson();
        let Some((name, count)) = with(|a| a.learning.course.lessons.get(i).map(|l| (l.name.clone(), l.cards.len()))) else {
            return;
        };
        ask(&format!("Obrisati lekciju „{name}” i sve njene reči ({count})?"), move || {
            if report(with(|a| a.learning.course.remove_lesson(i))) {
                ui().global::<Learning>().set_current(0);
                show_lessons();
                refresh();
            }
        });
    });
    l.on_add_card(|| {
        let ui = ui();
        let l = ui.global::<Learning>();
        let text = |s: slint::SharedString| s.trim().to_owned();
        let card = Card {
            word: text(l.get_word()),
            translation: text(l.get_translation()),
            example: text(l.get_example()),
            note: text(l.get_note()),
            ..Default::default()
        };
        if report(with(|a| a.learning.course.add_card(lesson_of(&l), card))) {
            for clear in [Learning::set_word, Learning::set_translation, Learning::set_example, Learning::set_note] {
                clear(&l, "".into());
            }
            refresh();
            status(Tone::Good, "Reč je dodata.");
        }
    });
    l.on_remove_card(|i| {
        let at = lesson();
        report(with(|a| a.learning.course.remove_card(at, i as usize)));
        refresh();
    });
    l.on_start(|| {
        let at = lesson();
        with(|a| {
            let s = &mut a.learning;
            s.done = 0;
            s.queue = s.course.due(at, today()).into();
            // Kad ništa nije na redu, vežba se cela lekcija.
            if s.queue.is_empty() {
                s.queue = (0..s.course.lessons.get(at).map_or(0, |l| l.cards.len())).collect();
            }
        });
        show_question();
    });
    l.on_check(|| {
        let (at, ui) = (lesson(), ui());
        let l = ui.global::<Learning>();
        let answer = l.get_answer();
        with(|a| {
            let s = &a.learning;
            let Some(card) = s.queue.front().and_then(|&i| s.course.lessons.get(at)?.cards.get(i)) else { return };
            l.set_verdict(match check_answer(card, &answer) {
                Answer::Wrong => 0,
                Answer::Almost => 1,
                Answer::Correct => 2,
            });
            l.set_solution((&card.translation).into());
            let extra: Vec<&str> = [&card.example, &card.note].into_iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect();
            l.set_question_extra(extra.join("  |  ").into());
            l.set_answered(true);
        });
    });
    l.on_next(|known| {
        let at = lesson();
        let result = with(|a| {
            let s = &mut a.learning;
            let Some(card) = s.queue.pop_front() else { return Ok(()) };
            if known {
                s.done += 1;
            } else {
                s.queue.push_back(card);
            }
            s.course.grade(at, card, known, today())
        });
        report(result);
        show_question();
    });
    l.on_stop(|| finish("Vežba je prekinuta. Napredak je sačuvan."));
    show_lessons();
    refresh();
}

fn lesson_of(l: &Learning) -> usize {
    l.get_current().max(0) as usize
}

fn finish(message: &str) {
    ui().global::<Learning>().set_practicing(false);
    refresh();
    status(Tone::Good, message);
}

fn show_question() {
    let (at, ui) = (lesson(), ui());
    let l = ui.global::<Learning>();
    let question = with(|a| {
        let s = &a.learning;
        let card = s.course.lessons.get(at)?.cards.get(*s.queue.front()?)?;
        Some((card.word.clone(), format!("Naučeno: {}, preostalo: {}", s.done, s.queue.len())))
    });
    let Some((word, progress)) = question else {
        return finish("Vežba je završena.");
    };
    l.set_question(word.into());
    l.set_question_extra("".into());
    l.set_progress(progress.into());
    l.set_answer("".into());
    l.set_answered(false);
    l.set_practicing(true);
}

fn show_lessons() {
    let names: Vec<slint::SharedString> = with(|a| {
        let name = |l: &jezicar_core::learning::Lesson| {
            if l.language.is_empty() { l.name.clone() } else { format!("{} ({})", l.name, l.language) }
        };
        a.learning.course.lessons.iter().map(|l| name(l).into()).collect()
    });
    ui().global::<Learning>().set_lessons(model(names));
}

fn refresh() {
    let (at, ui) = (lesson(), ui());
    let l = ui.global::<Learning>();
    let (rows, due) = with(|a| {
        let c = &a.learning.course;
        let rows: Vec<CardRow> = c.lessons.get(at).map_or(vec![], |l| {
            l.cards
                .iter()
                .map(|c| CardRow {
                    word: (&c.word).into(),
                    translation: (&c.translation).into(),
                    extra: [&c.example, &c.note].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("  |  ").into(),
                    level: format!("nivo {}/5", c.level).into(),
                })
                .collect()
        });
        (rows, c.due(at, today()).len())
    });
    l.set_due_info(if rows.is_empty() { "".into() } else { format!("Reči: {}, za ponavljanje danas: {due}", rows.len()).into() });
    l.set_cards(model(rows));
}
