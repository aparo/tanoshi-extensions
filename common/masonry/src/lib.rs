use anyhow::{Result, anyhow};
use bytes::Bytes;
use networking::FlareClient;
use scraper::{Html, Selector};
use tanoshi_lib::prelude::{ChapterInfo, MangaInfo};

fn img_attr(el: &scraper::ElementRef) -> Option<String> {
    let v = el.value();
    // Mirror Kotlin imgAttr(): srcset first, then various data attrs, then src
    if let Some(srcset) = v.attr("srcset") {
        if !srcset.is_empty() {
            return Some(srcset.split_whitespace().next()?.to_string());
        }
    }
    v.attr("data-cfsrc")
        .or_else(|| v.attr("data-src"))
        .or_else(|| v.attr("data-lazy-src"))
        .or_else(|| v.attr("src"))
        .map(|s| s.to_string())
}

fn parse_manga_list(base_url: &str, source_id: i64, body: &str) -> Result<Vec<MangaInfo>> {
    let doc = Html::parse_document(body);

    // Exclude video entries; scraper supports :has() via selectors crate
    let item_sel = Selector::parse(".list-gallery figure")
        .map_err(|e| anyhow!("selector error: {:?}", e))?;
    let img_sel =
        Selector::parse("img").map_err(|e| anyhow!("selector error: {:?}", e))?;

    let mangas = doc
        .select(&item_sel)
        .filter_map(|item| {
            let a = item.select(&Selector::parse("a").ok()?).next()?;
            let path = a.value().attr("href")?.replace(base_url, "");
            // prefer title attribute, fall back to text content
            let title = a
                .value()
                .attr("title")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| a.text().collect::<String>().trim().to_string());
            if title.is_empty() {
                return None;
            }
            // skip video entries (href contains /video/)
            if path.contains("/video/") {
                return None;
            }
            let cover_url = item
                .select(&img_sel)
                .find_map(|img| img_attr(&img))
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

/// Popular manga list.
/// Page 1 → `{url}/`, Page 2 → `{url}/archive/`, Page 3+ → `{url}/archive/page/{page-1}/`
pub fn get_popular_manga(
    url: &str,
    source_id: i64,
    page: i64,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let page_url = match page {
        1 => url.to_string(),
        2 => format!("{}/archive/", url),
        n => format!("{}/archive/page/{}/", url, n - 1),
    };
    let body = client.fetch_text(&page_url)?;
    parse_manga_list(url, source_id, &body)
}

/// Latest updates list: `{url}/updates/sort/newest/mpage/{page}/`
pub fn get_latest_manga(
    url: &str,
    source_id: i64,
    page: i64,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let page_url = format!("{}/updates/sort/newest/mpage/{}/", url, page);
    let body = client.fetch_text(&page_url)?;
    parse_manga_list(url, source_id, &body)
}

/// Text search: `{url}/search/post/{query}/mpage/{page}/`
pub fn search_manga(
    url: &str,
    source_id: i64,
    page: i64,
    query: &str,
    client: &FlareClient,
) -> Result<Vec<MangaInfo>> {
    let encoded = urlencoding::encode(query.trim());
    let page_url = format!("{}/search/post/{}/mpage/{}/", url, encoded, page);
    let body = client.fetch_text(&page_url)?;
    parse_manga_list(url, source_id, &body)
}

/// Parse gallery detail page for metadata.
pub fn get_manga_detail(url: &str, path: &str, source_id: i64, client: &FlareClient) -> Result<MangaInfo> {
    let body = client.fetch_text(&format!("{}{}", url, path))?;
    let doc = Html::parse_document(&body);

    let title_sel = Selector::parse("h1, h2.title, .title")
        .map_err(|e| anyhow!("selector error: {:?}", e))?;
    let artist_sel = Selector::parse(r#"p.link-btn a[href*="/model/"]"#)
        .map_err(|e| anyhow!("selector error: {:?}", e))?;
    let genre_sel = Selector::parse(r#"p.link-btn a[href*="/tag/"]"#)
        .map_err(|e| anyhow!("selector error: {:?}", e))?;
    let desc_sel = Selector::parse("#content > p")
        .map_err(|e| anyhow!("selector error: {:?}", e))?;
    let img_sel =
        Selector::parse("img").map_err(|e| anyhow!("selector error: {:?}", e))?;

    let title = doc
        .select(&title_sel)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let author: Vec<String> = doc
        .select(&artist_sel)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let genre: Vec<String> = doc
        .select(&genre_sel)
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let description = doc
        .select(&desc_sel)
        .map(|el| el.text().collect::<String>())
        .next()
        .map(|s| s.trim().to_string());

    let cover_url = doc
        .select(&img_sel)
        .find_map(|img| img_attr(&img))
        .unwrap_or_default();

    Ok(MangaInfo {
        source_id,
        title,
        author,
        genre,
        status: None,
        description,
        path: path.to_string(),
        cover_url,
    })
}

/// Masonry galleries always have a single "Gallery" chapter.
pub fn get_chapters(path: &str, source_id: i64) -> Vec<ChapterInfo> {
    vec![ChapterInfo {
        source_id,
        title: "Gallery".to_string(),
        path: path.to_string(),
        number: 1.0,
        scanlator: None,
        uploaded: 0,
    }]
}

pub fn get_image_bytes(url: &str, client: &FlareClient) -> Result<Bytes> {
    client.fetch_bytes(url)
}

/// Parse gallery pages from `.list-gallery a` elements pointing to CDN URLs.
pub fn get_pages(url: &str, path: &str, client: &FlareClient) -> Result<Vec<String>> {
    let body = client.fetch_text(&format!("{}{}", url, path))?;
    let doc = Html::parse_document(&body);

    let sel = Selector::parse(".list-gallery a")
        .map_err(|e| anyhow!("selector error: {:?}", e))?;

    Ok(doc
        .select(&sel)
        .filter_map(|a| a.value().attr("href"))
        .filter(|href| href.contains("cdn."))
        .map(|s| s.to_string())
        .collect())
}
