use bytes::Bytes;
use lazy_static::lazy_static;
use masonry::{get_chapters, get_image_bytes, get_latest_manga, get_manga_detail, get_pages, get_popular_manga, search_manga};
use networking::{FlareClient, build_rate_limited_flaresolverr_client};
use std::env;
use tanoshi_lib::prelude::{Extension, Input, Lang, PluginRegistrar, SourceInfo};

tanoshi_lib::export_plugin!(register);

fn register(registrar: &mut dyn PluginRegistrar) {
    registrar.register_function(Box::new(PlaymateHunter::default()));
}

lazy_static! {
    static ref PREFERENCES: Vec<Input> = vec![];
}

const ID: i64 = 40;
const NAME: &str = "Playmate Hunter";
const URL: &str = "https://pmatehunter.com";
const REQUESTS_PER_SECOND: f64 = 5.0;

pub struct PlaymateHunter {
    preferences: Vec<Input>,
    client: FlareClient,
}

impl Default for PlaymateHunter {
    fn default() -> Self {
        Self {
            preferences: PREFERENCES.clone(),
            client: build_rate_limited_flaresolverr_client(URL, Some(REQUESTS_PER_SECOND)),
        }
    }
}

impl Extension for PlaymateHunter {
    fn set_preferences(&mut self, preferences: Vec<Input>) -> anyhow::Result<()> {
        for input in preferences {
            for pref in self.preferences.iter_mut() {
                if input.eq(pref) {
                    *pref = input.clone();
                }
            }
        }
        Ok(())
    }

    fn get_preferences(&self) -> anyhow::Result<Vec<Input>> {
        Ok(self.preferences.clone())
    }

    fn get_source_info(&self) -> SourceInfo {
        SourceInfo {
            id: ID,
            name: NAME.to_string(),
            url: URL.to_string(),
            version: env!("CARGO_PKG_VERSION"),
            icon: "",
            languages: Lang::Single("all".to_string()),
            nsfw: true,
        }
    }

    fn get_popular_manga(&self, page: i64) -> anyhow::Result<Vec<tanoshi_lib::prelude::MangaInfo>> {
        get_popular_manga(URL, ID, page, &self.client)
    }

    fn get_latest_manga(&self, page: i64) -> anyhow::Result<Vec<tanoshi_lib::prelude::MangaInfo>> {
        get_latest_manga(URL, ID, page, &self.client)
    }

    fn search_manga(
        &self,
        page: i64,
        query: Option<String>,
        _: Option<Vec<Input>>,
    ) -> anyhow::Result<Vec<tanoshi_lib::prelude::MangaInfo>> {
        if let Some(query) = query {
            search_manga(URL, ID, page, &query, &self.client)
        } else {
            anyhow::bail!("query can not be empty")
        }
    }

    fn get_manga_detail(&self, path: String) -> anyhow::Result<tanoshi_lib::prelude::MangaInfo> {
        get_manga_detail(URL, &path, ID, &self.client)
    }

    fn get_chapters(&self, path: String) -> anyhow::Result<Vec<tanoshi_lib::prelude::ChapterInfo>> {
        Ok(get_chapters(&path, ID))
    }

    fn get_pages(&self, path: String) -> anyhow::Result<Vec<String>> {
        get_pages(URL, &path, &self.client)
    }

    fn get_image_bytes(&self, url: String) -> anyhow::Result<Bytes> {
        get_image_bytes(&url, &self.client)
    }
}
