use bytes::Bytes;
use lazy_static::lazy_static;
use madara::{
    get_chapters_old_ajax, get_latest_manga, get_manga_detail, get_pages, get_popular_manga,
    search_manga,
};
use networking::{FlareClient, build_rate_limited_flaresolverr_client};
use std::env;
use tanoshi_lib::prelude::{Extension, Input, Lang, PluginRegistrar, SourceInfo};

tanoshi_lib::export_plugin!(register);

fn register(registrar: &mut dyn PluginRegistrar) {
    registrar.register_function(Box::new(GrabberZone::default()));
}

lazy_static! {
    static ref PREFERENCES: Vec<Input> = vec![];
}

const ID: i64 = 32;
const NAME: &str = "Grabber Zone";
const URL: &str = "https://grabber.zone";
const REQUESTS_PER_SECOND: f64 = 5.0;
const LATEST_MANGA_URL: &str = "https://grabber.zone/recent/";

/// Chapter name comes from the second anchor (adjacent sibling), matching
/// Kotlin: `element.selectFirst("a + a")!!.text()`
const CHAPTER_NAME_SELECTOR: &str = "a + a";

pub struct GrabberZone {
    preferences: Vec<Input>,
    client: FlareClient,
}

impl Default for GrabberZone {
    fn default() -> Self {
        Self {
            preferences: PREFERENCES.clone(),
            client: build_rate_limited_flaresolverr_client(URL, Some(REQUESTS_PER_SECOND)),
        }
    }
}

impl Extension for GrabberZone {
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
            nsfw: false,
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
            search_manga(URL, ID, page, &query, false, &self.client)
        } else {
            anyhow::bail!("query can not be empty")
        }
    }

    fn get_manga_detail(&self, path: String) -> anyhow::Result<tanoshi_lib::prelude::MangaInfo> {
        get_manga_detail(URL, &path, ID, &self.client)
    }

    fn get_chapters(&self, path: String) -> anyhow::Result<Vec<tanoshi_lib::prelude::ChapterInfo>> {
        // useNewChapterEndpoint = false (default), dateFormat = dd.MM.yyyy (%d.%m.%Y)
        get_chapters_old_ajax(URL, &path, ID, Some(CHAPTER_NAME_SELECTOR), &self.client)
    }

    fn get_pages(&self, path: String) -> anyhow::Result<Vec<String>> {
        get_pages(URL, &path, &self.client)
    }

    fn get_image_bytes(&self, url: String) -> anyhow::Result<Bytes> {
        self.client.fetch_bytes(&url)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn create_test_instance() -> GrabberZone {
        let preferences: Vec<Input> = vec![];

        let mut comics_valley: GrabberZone = GrabberZone::default();

        comics_valley.set_preferences(preferences).unwrap();

        comics_valley
    }

    #[test]
    fn test_get_latest_manga() {
        let comics: GrabberZone = create_test_instance();

        let res1 = comics.get_latest_manga(1).unwrap();
        assert!(!res1.is_empty());

        let res2 = comics.get_latest_manga(2).unwrap();
        assert!(!res2.is_empty());

        assert_ne!(
            res1[0].path, res2[0].path,
            "{} should be different than {}",
            res1[0].path, res2[0].path
        );
    }

    #[test]
    fn test_get_popular_manga() {
        let comics: GrabberZone = create_test_instance();

        let res = comics.get_popular_manga(1).unwrap();
        assert!(!res.is_empty());
    }

    #[test]
    fn test_search_manga() {
        let comics: GrabberZone = create_test_instance();

        let res = comics
            .search_manga(1, Some("the+only".to_string()), None)
            .unwrap();

        assert!(!res.is_empty());
    }

    #[test]
    fn test_get_manga_detail() {
        let comics: GrabberZone = create_test_instance();

        let res = comics
            .get_manga_detail("/comics/sonic-idw/".to_string())
            .unwrap();

        assert!(!res.title.is_empty());
    }

    #[test]
    fn test_get_chapters() {
        let comics: GrabberZone = create_test_instance();

        let res = comics
            .get_chapters("/comics/sonic-idw/".to_string())
            .unwrap();

        assert!(!res.is_empty());
        println!("{res:?}");
    }

    #[test]
    fn test_get_pages() {
        let comics: GrabberZone = create_test_instance();

        let res = comics
            .get_pages("/comics/sonic-idw/sonic-the-hedgehog-68/".to_string())
            .unwrap();

        assert!(!res.is_empty());
    }
}
