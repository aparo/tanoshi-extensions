use anyhow::{Result, anyhow};
use chrono::{DateTime, NaiveDateTime, Utc};
use networking::{FlareClient, RateLimitedAgent};
use scraper::{ElementRef, Html, Selector};
use tanoshi_lib::prelude::{ChapterInfo, MangaInfo};

// A trait to abstract over different HTTP clients for fetching manga details.
pub trait DetailClient {
    fn fetch_body(&self, url: &str) -> anyhow::Result<String>;
}

impl DetailClient for FlareClient {
    fn fetch_body(&self, url: &str) -> anyhow::Result<String> {
        // use your FlareClient GET path (Cloudflare-aware)
        self.get_text(url)
    }
}

impl DetailClient for RateLimitedAgent {
    fn fetch_body(&self, url: &str) -> anyhow::Result<String> {
        let mut resp = self.get(url).call()?;
        let body = resp.body_mut().read_to_string()?;
        Ok(body)
    }
}

fn get_data_src(el: &ElementRef) -> Option<String> {
    el.value()
        .attr("data-lazy-src")
        .or_else(|| el.value().attr("data-src"))
        .or_else(|| el.value().attr("src"))
        .map(|s| s.to_string())
}

pub fn parse_manga_list(
    url: &str,
    source_id: i64,
    body: &str,
    selector: &Selector,
    is_selector_url: bool,
) -> Result<Vec<MangaInfo>> {
    let mut manga = vec![];

    let doc = Html::parse_document(body);
    let selector_name = Selector::parse(if is_selector_url {
        "div.item-summary > a > h3, div.data > h3 > a, div.post-title > h3"
    } else {
        "div.item-summary > a > h3, div.data > h3 > a, div.post-title > h3 > a"
    })
    .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_url = Selector::parse("div.data a, div.post-title a, div.item-thumb a")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_img =
        Selector::parse("img").map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    for el in doc.select(selector) {
        // println!("{}", el.html());

        // for item in el.select(&selector_name) {
        //     println!(
        //         "{}",
        //         item.last_child()
        //             .unwrap()
        //             .value()
        //             .as_text()
        //             .unwrap()
        //             .to_string()
        //     );
        // }

        let title = el
            .select(&selector_name)
            .next()
            .and_then(|item| item.last_child())
            .and_then(|t| t.value().as_text())
            .unwrap()
            .trim()
            .to_string();

        manga.push(MangaInfo {
            source_id,
            title,
            author: vec![],
            genre: vec![],
            status: None,
            description: None,
            path: if is_selector_url {
                el.value().attr("href").unwrap().replace(url, "")
            } else {
                el.select(&selector_url)
                    .next()
                    .unwrap()
                    .value()
                    .attr("href")
                    .unwrap_or_default()
                    .replace(url, "")
            },
            cover_url: get_data_src(&el.select(&selector_img).next().unwrap()).unwrap_or_default(),
        })
    }

    Ok(manga)
}

pub fn get_latest_manga(
    url: &str,
    source_id: i64,
    page: i64,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let form: &[(&str, &str)] = &[
        ("action", "madara_load_more"),
        ("page", &(page - 1).to_string()),
        ("template", "madara-core/content/content-archive"),
        ("vars[orderby]", "meta_value_num"),
        ("vars[paged]", "1"),
        ("vars[posts_per_page]", "20"),
        ("vars[post_type]", "wp-manga"),
        ("vars[post_status]", "publish"),
        ("vars[meta_key]", "_latest_update"),
        ("vars[order]", "desc"),
        ("vars[sidebar]", "right"),
        ("vars[manga_archives_item_layout]", "big_thumbnail"),
        ("vars[meta_query][0][key]", "_wp_manga_chapter_type"),
        ("vars[meta_query][0][value]", "manga"),
    ];

    let body = client.post_form_text(&format!("{}/wp-admin/admin-ajax.php", url), form)?;

    let selector = Selector::parse("div.page-item-detail")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_manga_list(url, source_id, &body, &selector, false)
}

pub fn get_popular_manga(
    url: &str,
    source_id: i64,
    page: i64,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let form: &[(&str, &str)] = &[
        ("action", "madara_load_more"),
        ("page", &(page - 1).to_string()),
        ("template", "madara-core/content/content-archive"),
        ("vars[orderby]", "meta_value_num"),
        ("vars[paged]", "1"),
        ("vars[posts_per_page]", "20"),
        ("vars[post_type]", "wp-manga"),
        ("vars[post_status]", "publish"),
        ("vars[meta_key]", "_wp_manga_views"),
        ("vars[order]", "desc"),
        ("vars[sidebar]", "full"),
        ("vars[manga_archives_item_layout]", "big_thumbnail"),
        ("vars[meta_query][0][key]", "_wp_manga_chapter_type"),
        ("vars[meta_query][0][value]", "manga"),
    ];

    let body = client.post_form_text(&format!("{}/wp-admin/admin-ajax.php", url), form)?;

    let selector = Selector::parse("div.page-item-detail")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_manga_list(url, source_id, &body, &selector, false)
}

pub fn search_manga_old(
    url: &str,
    source_id: i64,
    page: i64,
    query: &str,
    client: &RateLimitedAgent,
) -> Result<Vec<MangaInfo>> {
    let mut resp = client
        .get(&format!("{}/search?q={}&page={}", url, query, page))
        .call()?;
    let body = resp.body_mut().read_to_string()?;

    let selector =
        Selector::parse(".manga-item").map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_manga_list(url, source_id, &body, &selector, false)
}

pub fn search_manga(
    url: &str,
    source_id: i64,
    page: i64,
    query: &str,
    is_selector_url: bool,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let form: &[(&str, &str)] = &[
        ("action", "madara_load_more"),
        ("vars[s]", query),
        ("template", "madara-core/content/content-search"),
        ("vars[paged]", "1"),
        ("vars[template]", "archive"),
        ("vars[post_type]", "wp-manga"),
        ("vars[post_status]", "publish"),
        ("vars[sidebar]", "right"),
        ("vars[manga_archives_item_layout]", "big_thumbnail"),
        ("vars[posts_per_page]", "20"),
        ("vars[meta_query][0][key]", "_wp_manga_chapter_type"),
        ("vars[meta_query][0][value]", "manga"),
        ("page", &(page - 1).to_string()),
    ];

    let body = client.post_form_text(&format!("{}/wp-admin/admin-ajax.php", url), form)?;

    let selector = if is_selector_url {
        Selector::parse("a").map_err(|e| anyhow!("failed to parse selector: {:?}", e))?
    } else {
        Selector::parse("div.c-tabs-item__content")
            .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?
    };

    parse_manga_list(url, source_id, &body, &selector, is_selector_url)
}

pub fn get_manga_detail<C: DetailClient>(
    url: &str,
    path: &str,
    source_id: i64,
    client: &C,
) -> Result<MangaInfo> {
    let body = client.fetch_body(&format!("{}{}", url, path))?;

    let doc = Html::parse_document(&body);

    let selector_name =
        Selector::parse(r#"div.post-title h3, div.post-title h1, div.series-title h1"#)
            .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_img = Selector::parse(".summary_image img, .series-img img")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_artist = Selector::parse(".artist-content a")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_genre = Selector::parse(r#".genres-content a"#)
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_desc = Selector::parse("div.description-summary div.summary__content, div.summary_content div.post-content_item > h5 + div, div.summary_content div.manga-excerpt, div.summary-text p, div.summary-container")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    Ok(MangaInfo {
        source_id,
        title: doc
            .select(&selector_name)
            .next()
            .and_then(|item| item.last_child())
            .and_then(|t| t.value().as_text())
            .unwrap()
            .trim()
            .to_string(),
        author: doc
            .select(&selector_artist)
            .flat_map(|el| el.text())
            .map(|s| s.to_string())
            .collect(),
        genre: doc
            .select(&selector_genre)
            .flat_map(|el| el.text())
            .map(|s| s.to_string())
            .collect(),
        status: None,
        description: Option::from(
            doc.select(&selector_desc)
                .flat_map(|el| el.text())
                .collect::<Vec<&str>>()
                .join("")
                .trim()
                .to_string(),
        ),
        path: path.to_string().replace(url, ""),
        cover_url: doc
            .select(&selector_img)
            .find_map(|el| get_data_src(&el))
            .unwrap_or_default(),
    })
}

fn parse_chapters(
    url: &str,
    doc: &Html,
    selector: &Selector,
    selector_chapter_name: &Selector,
    selector_chapter_time: &Selector,
    selector_chapter_url: &Selector,
    source_id: i64,
) -> Result<Vec<ChapterInfo>> {
    let mut chapters: Vec<ChapterInfo> = doc
        .select(selector)
        .map(|el| {
            let chapter_name = el
                .select(selector_chapter_name)
                .flat_map(|el| el.text())
                .collect::<Vec<&str>>()
                .join("")
                .trim()
                .to_string();
            let chapter_time = el
                .select(selector_chapter_time)
                .flat_map(|el| el.text())
                .collect::<Vec<&str>>()
                .join("");
            let chapter_time = format!("{} 00:00", chapter_time.trim());

            let uploaded = if let Ok(dt) =
                NaiveDateTime::parse_from_str(&chapter_time, "%B %d, %Y %H:%M")
            {
                dt
            } else if let Ok(dt) = NaiveDateTime::parse_from_str(&chapter_time, "%d %b %Y %H:%M") {
                dt
            } else if let Ok(dt) = NaiveDateTime::parse_from_str(&chapter_time, "%d/%m/%Y %H:%M") {
                dt
            } else if let Ok(dt) = NaiveDateTime::parse_from_str(&chapter_time, "%d.%m.%Y %H:%M") {
                dt
            } else {
                DateTime::<Utc>::from_timestamp(0, 0).unwrap().naive_utc()
            }
            .and_utc()
            .timestamp();

            ChapterInfo {
                source_id,
                title: chapter_name.clone(),
                path: el
                    .select(selector_chapter_url)
                    .next()
                    .unwrap()
                    .value()
                    .attr("href")
                    .unwrap()
                    .to_string()
                    .replace(url, ""),
                number: chapter_name
                    .replace("Chapter ", "")
                    .split(' ')
                    .next()
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or_default(),
                scanlator: None,
                uploaded,
            }
        })
        .collect();
    if all_chapter_number_zero(&chapters) {
        // If all chapter numbers are 0, set them to their reverse index to preserve order.
        let total = chapters.len();
        for (i, chapter) in chapters.iter_mut().enumerate() {
            chapter.number = (total - i) as f64;
        }
    }

    Ok(chapters)
}

fn all_chapter_number_zero(chapters: &[ChapterInfo]) -> bool {
    chapters.iter().all(|c| c.number == 0.0)
}

pub fn get_chapters_old(
    url: &str,
    path: &str,
    source_id: i64,
    client: &RateLimitedAgent,
) -> Result<Vec<ChapterInfo>> {
    let mut resp = client.get(&format!("{}{}", url, path)).call()?;
    let body = resp.body_mut().read_to_string()?;

    let doc = Html::parse_document(&body);

    let selector = Selector::parse(r#"#chapterlist .a-h.wleft"#)
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_chapter_name = Selector::parse(r#".chapter-name"#)
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_chapter_time = Selector::parse(r#".chapter-time"#)
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_chapter_url = Selector::parse(".chapter-name")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_chapters(
        url,
        &doc,
        &selector,
        &selector_chapter_name,
        &selector_chapter_time,
        &selector_chapter_url,
        source_id,
    )
}

pub fn get_chapters(
    url: &str,
    path: &str,
    source_id: i64,
    chapter_name_selector: Option<&str>,
    client: &FlareClient,
) -> Result<Vec<ChapterInfo>> {
    let body = client.post_empty_text(
        &format!("{}{}ajax/chapters", url, path),
        &[
            ("Referer", url),
            ("Content-Length", "0"),
            ("X-Requested-With", "XMLHttpRequest"),
        ],
    )?;

    let doc = Html::parse_document(&body);

    let selector = Selector::parse("li.wp-manga-chapter,li.chapter-li")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_chapter_name = Selector::parse(chapter_name_selector.unwrap_or("a"))
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_chapter_url =
        Selector::parse("a").map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let selector_chapter_time = Selector::parse(".chapter-release-date")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_chapters(
        url,
        &doc,
        &selector,
        &selector_chapter_name,
        &selector_chapter_time,
        &selector_chapter_url,
        source_id,
    )
}

/// Parse a manga list page where each item's URL and title come from a single `<a>` element.
/// `item_sel` selects the container elements; within each, the last `<a>` matched by `a_sel`
/// that does NOT have `target="_self"` is used for the URL and title.
fn parse_manga_list_a(
    base_url: &str,
    source_id: i64,
    body: &str,
    item_sel: &Selector,
    a_sel: &Selector,
) -> Result<Vec<MangaInfo>> {
    let doc = Html::parse_document(body);
    let img_sel =
        Selector::parse("img").map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let mangas = doc
        .select(item_sel)
        .filter_map(|item| {
            let a = item
                .select(a_sel)
                .filter(|a| a.value().attr("target") != Some("_self"))
                .last()?;

            let path = a.value().attr("href")?.replace(base_url, "");
            let title = a.text().collect::<String>().trim().to_string();
            if title.is_empty() {
                return None;
            }
            let cover_url = item
                .select(&img_sel)
                .find_map(|img| get_data_src(&img))
                .unwrap_or_default();

            Some(MangaInfo {
                source_id,
                title,
                author: vec![],
                genre: vec![],
                status: None,
                description: None,
                path,
                cover_url,
            })
        })
        .collect();

    Ok(mangas)
}

fn page_suffix(page: i64) -> String {
    if page <= 1 {
        String::new()
    } else {
        format!("page/{}/", page)
    }
}

/// Fetch popular manga using a direct GET request (for sites with `useLoadMoreRequest = Never`).
/// `manga_sub_string` is the URL segment, e.g. `"comic"` or `"manga"`.
/// `a_sel` is the CSS selector for the anchor element within each `.page-item-detail` item.
pub fn get_popular_manga_direct(
    url: &str,
    manga_sub_string: &str,
    source_id: i64,
    page: i64,
    a_sel: &str,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let page_url = format!(
        "{}/{}/{}?m_orderby=views",
        url,
        manga_sub_string,
        page_suffix(page)
    );
    let body = client.fetch_text(&page_url)?;

    let item_sel = Selector::parse("div.page-item-detail")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;
    let a_sel = Selector::parse(a_sel).map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_manga_list_a(url, source_id, &body, &item_sel, &a_sel)
}

/// Fetch latest manga using a direct GET request (for sites with `useLoadMoreRequest = Never`).
pub fn get_latest_manga_direct(
    url: &str,
    manga_sub_string: &str,
    source_id: i64,
    page: i64,
    a_sel: &str,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let page_url = format!(
        "{}/{}/{}?m_orderby=latest",
        url,
        manga_sub_string,
        page_suffix(page)
    );
    let body = client.fetch_text(&page_url)?;

    let item_sel = Selector::parse("div.page-item-detail")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;
    let a_sel = Selector::parse(a_sel).map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_manga_list_a(url, source_id, &body, &item_sel, &a_sel)
}

/// Search manga using a direct GET request (for sites with `useLoadMoreRequest = Never`).
pub fn search_manga_direct(
    url: &str,
    source_id: i64,
    page: i64,
    query: &str,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let page_url = format!(
        "{}/{}?s={}&post_type=wp-manga",
        url,
        page_suffix(page),
        query
    );
    let body = client.fetch_text(&page_url)?;

    let item_sel = Selector::parse("div.c-tabs-item__content")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;
    let a_sel = Selector::parse("div.post-title a")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    parse_manga_list_a(url, source_id, &body, &item_sel, &a_sel)
}

/// Fetch chapters mirroring the Kotlin Madara `chapterListParse` logic with `useNewChapterEndpoint = false`.
///
/// 1. Fetch the manga page and try to parse `li.wp-manga-chapter` directly.
/// 2. If none found and `div[id^=manga-chapters-holder][data-id]` exists, fall back to the old
///    AJAX endpoint: POST `/wp-admin/admin-ajax.php` with `action=manga_get_chapters&manga={id}`.
///
/// `chapter_name_selector` overrides the default `"a"` selector used to extract each chapter's
/// display name (e.g. `"a + a"` for sites where the name is in the second anchor).
pub fn get_chapters_old_ajax(
    url: &str,
    path: &str,
    source_id: i64,
    chapter_name_selector: Option<&str>,
    client: &FlareClient,
) -> Result<Vec<ChapterInfo>> {
    let page_body = client.fetch_text(&format!("{}{}", url, path))?;
    let page_doc = Html::parse_document(&page_body);

    let chapter_sel = Selector::parse("li.wp-manga-chapter, li.chapter-li")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;
    let selector_chapter_name = Selector::parse(chapter_name_selector.unwrap_or("a"))
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;
    let selector_chapter_url =
        Selector::parse("a").map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;
    let selector_chapter_time = Selector::parse(".chapter-release-date")
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    // Step 1: try parsing chapters directly from the page HTML.
    if page_doc.select(&chapter_sel).next().is_some() {
        return parse_chapters(
            url,
            &page_doc,
            &chapter_sel,
            &selector_chapter_name,
            &selector_chapter_time,
            &selector_chapter_url,
            source_id,
        );
    }

    // Step 2: fall back to old AJAX endpoint using data-id from the chapters holder.
    let holder_sel = Selector::parse(r#"div[id^="manga-chapters-holder"]"#)
        .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    let manga_id = page_doc
        .select(&holder_sel)
        .next()
        .and_then(|el| el.value().attr("data-id"))
        .ok_or_else(|| {
            anyhow!("no chapters found on page and manga-chapters-holder with data-id not found")
        })?
        .to_string();

    let form: &[(&str, &str)] = &[("action", "manga_get_chapters"), ("manga", &manga_id)];
    let chapter_body = client.post_form_text(&format!("{}/wp-admin/admin-ajax.php", url), form)?;

    let doc = Html::parse_document(&chapter_body);

    parse_chapters(
        url,
        &doc,
        &chapter_sel,
        &selector_chapter_name,
        &selector_chapter_time,
        &selector_chapter_url,
        source_id,
    )
}

pub fn get_pages(url: &str, path: &str, client: &FlareClient) -> Result<Vec<String>> {
    let body = client.post_empty_text(&format!("{}{}", url, path), &[("Referer", url)])?;

    let doc = Html::parse_document(&body);

    let selector = Selector::parse(
        r#"div.page-break, li.blocks-gallery-item, reading-content, div.theimage, img"#,
    )
    .map_err(|e| anyhow!("failed to parse selector: {:?}", e))?;

    Ok(doc
        .select(&selector)
        .flat_map(|el| get_data_src(&el))
        .map(|p| p.trim().to_string())
        .collect())
}
