use bytes::Bytes;
use lazy_static::lazy_static;
use madara::{
    get_chapters_old_ajax, get_latest_manga_direct, get_manga_detail, get_pages,
    get_popular_manga_direct, search_manga_direct,
};
use networking::{FlareClient, build_rate_limited_flaresolverr_client};
use std::env;
use tanoshi_lib::prelude::{Extension, Input, Lang, PluginRegistrar, SourceInfo};

tanoshi_lib::export_plugin!(register);

fn register(registrar: &mut dyn PluginRegistrar) {
    registrar.register_function(Box::new(AllPornComics::default()));
}

lazy_static! {
    static ref PREFERENCES: Vec<Input> = vec![];
}

const ID: i64 = 29;
const NAME: &str = "All Porn Comics";
const URL: &str = "https://allporncomics.co";
const REQUESTS_PER_SECOND: f64 = 10.0;
const MANGA_SUB_STRING: &str = "comic";
/// Selector for the URL/title anchor within each popular/latest manga list item.
/// Matches the Kotlin override: `popularMangaUrlSelector = "h3 > a:not([target=_self]):last-of-type"`
const POPULAR_URL_SELECTOR: &str = "h3 > a";

pub struct AllPornComics {
    preferences: Vec<Input>,
    client: FlareClient,
}

impl Default for AllPornComics {
    fn default() -> Self {
        Self {
            preferences: PREFERENCES.clone(),
            client: build_rate_limited_flaresolverr_client(URL, Some(REQUESTS_PER_SECOND)),
        }
    }
}

impl Extension for AllPornComics {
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
            icon: "https://i.imgur.com/q1r31vg.png",
            languages: Lang::Single("en".to_string()),
            nsfw: true,
        }
    }

    fn get_popular_manga(&self, page: i64) -> anyhow::Result<Vec<tanoshi_lib::prelude::MangaInfo>> {
        get_popular_manga_direct(
            URL,
            MANGA_SUB_STRING,
            ID,
            page,
            POPULAR_URL_SELECTOR,
            &self.client,
        )
    }

    fn get_latest_manga(&self, page: i64) -> anyhow::Result<Vec<tanoshi_lib::prelude::MangaInfo>> {
        get_latest_manga_direct(
            URL,
            MANGA_SUB_STRING,
            ID,
            page,
            POPULAR_URL_SELECTOR,
            &self.client,
        )
    }

    fn search_manga(
        &self,
        page: i64,
        query: Option<String>,
        _: Option<Vec<Input>>,
    ) -> anyhow::Result<Vec<tanoshi_lib::prelude::MangaInfo>> {
        if let Some(query) = query {
            search_manga_direct(URL, ID, page, &query, &self.client)
        } else {
            anyhow::bail!("query can not be empty")
        }
    }

    fn get_manga_detail(&self, path: String) -> anyhow::Result<tanoshi_lib::prelude::MangaInfo> {
        get_manga_detail(URL, &path, ID, &self.client)
    }

    fn get_chapters(&self, path: String) -> anyhow::Result<Vec<tanoshi_lib::prelude::ChapterInfo>> {
        get_chapters_old_ajax(URL, &path, ID, None, &self.client)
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

    fn create_test_instance() -> AllPornComics {
        let preferences: Vec<Input> = vec![];

        let mut all_porn_comics: AllPornComics = AllPornComics::default();

        all_porn_comics.set_preferences(preferences).unwrap();

        all_porn_comics
    }

    #[test]
    fn test_get_latest_manga() {
        let all_porn_comics: AllPornComics = create_test_instance();

        let res1 = all_porn_comics.get_latest_manga(1).unwrap();
        assert!(!res1.is_empty());

        let res2 = all_porn_comics.get_latest_manga(2).unwrap();
        assert!(!res2.is_empty());

        assert_ne!(
            res1[0].path, res2[0].path,
            "{} should be different than {}",
            res1[0].path, res2[0].path
        );
    }

    #[test]
    fn test_get_popular_manga() {
        let all_porn_comics: AllPornComics = create_test_instance();

        let res = all_porn_comics.get_popular_manga(1).unwrap();
        assert!(!res.is_empty());
    }

    #[test]
    fn test_search_manga() {
        let all_porn_comics: AllPornComics = create_test_instance();

        let res = all_porn_comics
            .search_manga(1, Some("the+only".to_string()), None)
            .unwrap();

        assert!(!res.is_empty());
    }

    #[test]
    fn test_get_manga_detail() {
        let all_porn_comics: AllPornComics = create_test_instance();

        let res = all_porn_comics
            .get_manga_detail("/comic/pigking-hell-village/".to_string())
            .unwrap();

        assert!(!res.title.is_empty());
    }

    #[test]
    fn test_get_chapters() {
        let all_porn_comics: AllPornComics = create_test_instance();

        let res = all_porn_comics
            .get_chapters("/comic/pigking-hell-village/".to_string())
            .unwrap();

        // for chapter in &res {
        //     println!(
        //         "Chapter: {} - {} - {}",
        //         chapter.title, chapter.path, chapter.number
        //     );
        // }
        assert!(!res.is_empty());
        // println!("{res:?}");
    }

    #[test]
    fn test_get_pages() {
        let all_porn_comics: AllPornComics = create_test_instance();

        let res = all_porn_comics
            .get_pages("/comic/pigking-hell-village/hell-village-bulls-01-pigking/".to_string())
            .unwrap();

        assert!(!res.is_empty());
    }
}
