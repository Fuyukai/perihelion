use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, mpsc::Sender},
};

use js_sys::{Date, Function, Promise, Uint8Array};
use perihelion_game::Card;
use perihelion_window::{Keeper, Photo, Settings};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// Milliseconds until something is sent again after a failure.
const PAUSE: f64 = 2000.0;

/// Gives everything to the page, which has it kept elsewhere.
#[derive(Clone)]
pub struct PageKeeper {
    keep: Function,
    card: Parcel<Arc<Card>>,
    settings: Parcel<Settings>,
}

impl PageKeeper {
    /// Starts with what is kept already.
    pub fn new(keep: Function, card: Arc<Card>, settings: Settings) -> Self {
        Self {
            keep,
            card: Parcel::new("/save", card),
            settings: Parcel::new("/settings", settings),
        }
    }
}

impl Keeper for PageKeeper {
    fn keep_card(&mut self, card: &Arc<Card>) -> Result<(), String> {
        self.card.send(&self.keep, card, |card| {
            let contents = [card.bytes(), &card.more_bytes()].concat();
            Ok(Uint8Array::from(contents.as_slice()).into())
        })
    }

    fn keep_settings(&mut self, settings: &Settings) -> Result<(), String> {
        self.settings.send(&self.keep, settings, |settings| {
            let text = serde_json::to_string(settings).map_err(|problem| problem.to_string())?;
            Ok(text.into())
        })
    }

    fn keep_photo(&mut self, photo: Photo, report: Sender<Result<String, String>>) {
        let path = format!("/screenshot/{}", photo.scene);
        let file = Uint8Array::from(photo.file.as_slice());
        self.post(&path, &file, move |outcome| {
            let place = outcome.map(|place| place.as_string().unwrap_or_default());
            // Without a window nobody asks.
            let _ = report.send(place);
        });
    }

    fn keep_state(&mut self, place: usize, file: Arc<Vec<u8>>, report: Sender<Result<(), String>>) {
        let path = format!("/state/{place}");
        let file = Uint8Array::from(file.as_slice());
        self.post(&path, &file, move |outcome| {
            // Without a window nobody asks.
            let _ = report.send(outcome.map(drop));
        });
    }
}

impl PageKeeper {
    /// Gives a file to the page, and reports what became of it.
    fn post(
        &self,
        path: &str,
        file: &Uint8Array,
        report: impl FnOnce(Result<JsValue, String>) + 'static,
    ) {
        let called = self
            .keep
            .call2(&JsValue::NULL, &path.into(), file)
            .map(JsCast::unchecked_into::<Promise>);

        spawn_local(async move {
            let outcome = match called {
                Ok(promise) => JsFuture::from(promise).await,
                Err(problem) => Err(problem),
            };
            report(outcome.map_err(describe));
        });
    }
}

/// Something that is sent whenever it changes.
#[derive(Clone)]
struct Parcel<Content> {
    path: &'static str,
    /// What was sent last.
    sent: Content,
    progress: Rc<RefCell<Progress>>,
}

enum Progress {
    Arrived,
    OnItsWay,
    Failed {
        problem: String,
        /** Time in milliseconds. */
        at: f64,
    },
}

impl<Content: Clone + PartialEq> Parcel<Content> {
    fn new(path: &'static str, sent: Content) -> Self {
        Self {
            path,
            sent,
            progress: Rc::new(RefCell::new(Progress::Arrived)),
        }
    }

    /// Sends the content, unless it has arrived already or something else is on its way.
    ///
    /// Fails with the reason why the last one did not arrive.
    fn send(
        &mut self,
        keep: &Function,
        content: &Content,
        pack: impl FnOnce(&Content) -> Result<JsValue, String>,
    ) -> Result<(), String> {
        match &*self.progress.borrow() {
            Progress::OnItsWay => return Ok(()),
            Progress::Arrived if self.sent == *content => return Ok(()),
            Progress::Failed { problem, at } if Date::now() - at < PAUSE => {
                return Err(problem.clone());
            }
            _ => {}
        }

        let called = keep.call2(&JsValue::NULL, &self.path.into(), &pack(content)?);
        let promise: Promise = called.map_err(describe)?.unchecked_into();
        self.sent = content.clone();
        *self.progress.borrow_mut() = Progress::OnItsWay;

        let progress = Rc::clone(&self.progress);
        spawn_local(async move {
            let result = JsFuture::from(promise).await;
            *progress.borrow_mut() = match result {
                Ok(_) => Progress::Arrived,
                Err(problem) => Progress::Failed {
                    problem: describe(problem),
                    at: Date::now(),
                },
            };
        });
        Ok(())
    }
}

fn describe(problem: JsValue) -> String {
    match problem.dyn_into::<js_sys::Error>() {
        Ok(error) => error.message().into(),
        Err(other) => format!("{other:?}"),
    }
}
