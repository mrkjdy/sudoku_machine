use serde_json::Value;
use xtask::Result;

use crate::{browser::GameBrowser, game_ui::Game, native::GameNative};

#[derive(Debug)]
pub(crate) enum GameSession {
    Browser(GameBrowser),
    Native(Box<GameNative>),
}

impl GameSession {
    pub(crate) async fn reopen_game(&mut self) -> Result<()> {
        match self {
            Self::Browser(game) => game.reopen_game().await?,
            Self::Native(game) => game.reopen_game().await?,
        }
        self.wait_for_screen("Home").await
    }

    pub(crate) async fn corrupt_save(&self) -> Result<()> {
        match self {
            Self::Browser(game) => game.corrupt_save().await,
            Self::Native(game) => game.corrupt_save(),
        }
    }

    pub(crate) async fn saved_playthroughs(&self) -> Result<Vec<Value>> {
        match self {
            Self::Browser(game) => game.saved_playthroughs().await,
            Self::Native(game) => game.saved_playthroughs(),
        }
    }

    pub(crate) fn browser(&self) -> Result<&GameBrowser> {
        match self {
            Self::Browser(game) => Ok(game),
            Self::Native(_) => Err("This step requires the browser backend".into()),
        }
    }

    pub(crate) async fn save_failure_artifacts(&self, scenario: &str) {
        match self {
            Self::Browser(game) => game.save_failure_artifacts(scenario).await,
            Self::Native(game) => game.save_failure_artifacts(scenario).await,
        }
    }

    pub(crate) async fn close(self) -> Result<()> {
        match self {
            Self::Browser(game) => game.close().await,
            Self::Native(game) => game.close().await,
        }
    }
}

impl Game for GameSession {
    async fn open(&self) -> Result<()> {
        match self {
            Self::Browser(game) => game.open().await,
            Self::Native(game) => game.open().await,
        }
    }

    async fn type_text(&self, text: &str) -> Result<()> {
        match self {
            Self::Browser(game) => game.type_text(text).await,
            Self::Native(game) => game.type_text(text).await,
        }
    }

    async fn set_clipboard_text(&self, text: &str) -> Result<()> {
        match self {
            Self::Browser(game) => game.set_clipboard_text(text).await,
            Self::Native(game) => game.set_clipboard_text(text).await,
        }
    }

    async fn press_paste(&self) -> Result<()> {
        match self {
            Self::Browser(game) => game.press_paste().await,
            Self::Native(game) => game.press_paste().await,
        }
    }

    async fn press_escape(&self) -> Result<()> {
        match self {
            Self::Browser(game) => game.press_escape().await,
            Self::Native(game) => game.press_escape().await,
        }
    }

    async fn capture_checkpoint(&self) -> Result<()> {
        match self {
            Self::Browser(game) => game.capture_checkpoint().await,
            Self::Native(game) => game.capture_checkpoint().await,
        }
    }

    async fn click_target(&self, label: &str, component: &str, value: Value) -> Result<()> {
        match self {
            Self::Browser(game) => game.click_target(label, component, value).await,
            Self::Native(game) => game.click_target(label, component, value).await,
        }
    }

    async fn brp_request(&self, method: &str, params: Value) -> Result<Value> {
        match self {
            Self::Browser(game) => game.brp_request(method, params).await,
            Self::Native(game) => game.brp_request(method, params).await,
        }
    }
}
