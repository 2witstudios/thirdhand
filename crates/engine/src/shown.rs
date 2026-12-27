//! Names that only show something. A verb for looking is enough by itself: "View order". One for showing isn't,
//! since others may be shown it as well: "Show interest", "Show me as online". With it, what is shown has to be
//! known too.

use crate::known::{JOINS, JOINS_UNSPACED};
use crate::list::List;

/// What begins with one of these only looks: whatever follows is what is looked at.
static LOOKS: List = List::new(
    "\
    view, sort, sort by, group by, filter, filter by, arrange by, find, search, preview, scroll to, \
    sortieren nach, gruppieren nach, filtern nach, suche, suchen, voir, trier, classer par, grouper par, \
    filtrer, rechercher, chercher, aperçu, ver, ordenar por, agrupar por, filtrar, buscar, vista previa, \
    visualizar, classificar por, pesquisar, procurar, visualizza, vedi, ordina per, raggruppa per, \
    filtra, cerca, anteprima, bekijk, sorteren op, sorteer op, groeperen op, filteren op, zoeken, zoek, \
    sortera efter, sorter efter, zobacz, sortuj, filtruj, szukaj, podgląd, посмотреть, просмотреть, \
    просмотр, сортировать, найти, поиск, فرز حسب, ترتيب حسب, بحث, מיין, חפש, देखें, खोजें, zoom in on, \
    learn more about",
);
/// The same in languages without spaces.
static LOOKS_UNSPACED: List = List::new("查看, 檢視, 排序, 搜索, 搜尋, 筛选, 篩選, ค้นหา");
/// The same at the end, where some languages have their verbs.
static LOOKS_LAST: List = List::new(
    "\
    ansehen, suchen, sortieren, filtern, bekijken, görüntüle, देखें, 보기, 검색, 정렬",
);
/// The same without spaces.
static LOOKS_LAST_UNSPACED: List = List::new("排序, 検索, 並べ替え, を見る");

/// What begins with one of these shows something, to the person or to others.
static SHOWS: List = List::new(
    "\
    show, zeige, zeigen, afficher, mostrar, exibir, mostra, toon, vis, visa, pokaż, wyświetl, показать, \
    показывать, عرض, إظهار, הצג",
);
/// The same without spaces.
static SHOWS_UNSPACED: List = List::new("显示, 顯示, แสดง");
/// The same at the end.
static SHOWS_LAST: List = List::new("anzeigen, einblenden, ausblenden, weergeven, tonen, göster, 표시");
/// The same without spaces.
static SHOWS_LAST_UNSPACED: List = List::new("を表示, の表示");

/// What nobody else is shown: parts of a window, and more of what is there already.
static SHOWN: List = List::new(
    "\
    all, more, less, the rest, details, more details, info, help, options, more options, all options, \
    grid, gridlines, guides, ruler, rulers, margins, toolbar, sidebar, status bar, tab bar, path bar, \
    menu bar, panel, preview, outline, thumbnails, map, chart, table, list, columns, rows, headings, \
    formulas, comments, notes, line numbers, invisibles, hidden files, hidden items, page breaks, \
    in folder, order, orders, all orders, order details, order history, history, \
    transactions, all transactions, results, all results, replies, more replies, earlier messages, \
    older messages, full message, original, translation, original message, next, previous, today, \
    clipboard, fonts, colors, colours, favorites, favourites, bookmarks, downloads, calendar, week, \
    month, day, year, inbox, \
    alle, alles, mehr, weniger, raster, lineal, seitenleiste, symbolleiste, verlauf, gitternetzlinien, \
    bestellungen, bestellung, kommentare, notizen, ergebnisse, vorschau, nach oben, \
    tout, plus, moins, les détails, la grille, la règle, la barre latérale, l'historique, l'aperçu, \
    les commentaires, les résultats, détails, \
    todo, todos, más, menos, detalles, cuadrícula, regla, barra lateral, historial, comentarios, \
    resultados, tudo, mais, detalhes, grade, régua, histórico, comentários, \
    tutto, tutti, altro, meno, dettagli, griglia, righello, cronologia, commenti, risultati, \
    meer, minder, raster, liniaal, zijbalk, geschiedenis, opmerkingen, resultaten, \
    allt, mer, mindre, detaljer, rutnät, linjal, historik, kommentarer, alt, mere, gitter, historie, \
    wszystko, więcej, mniej, szczegóły, siatkę, linijkę, historię, komentarze, wyniki, \
    tümünü, daha fazla, ayrıntıları, kılavuzu, geçmişi, yorumları, \
    все, всё, ещё, еще, больше, меньше, подробности, сетку, линейку, историю, комментарии, результаты, \
    الكل, المزيد, التفاصيل, הכל, עוד, פרטים, \
    全部, 更多, 详情, 詳情, 详细信息, 网格, 標尺, 标尺, 边栏, 历史记录, 评论, \
    すべて, もっと, 詳細, 履歴, グリッド, ルーラー, サイドバー, 結果, \
    모두, 더, 자세히, 세부사항, 눈금자, 격자, เพิ่มเติม, ทั้งหมด, รายละเอียด",
);

/// Whether a name begins or ends with a word for showing something, and only shows it. `words` are its words
/// with one space around each; that nothing else stands in it is for the caller to see.
pub(crate) fn shows(words: &str) -> bool {
    let bare = words.trim();
    // Without the longest entry it begins with, or ends in.
    let first = |spaced: &List, unspaced: &List| {
        let one = |e| bare.strip_prefix(e).filter(|rest: &&str| rest.is_empty() || rest.starts_with(' '));
        let many = |e| bare.strip_prefix(e);
        spaced.all().filter_map(one).chain(unspaced.all().filter_map(many)).min_by_key(|r| r.len())
    };
    let last = |spaced: &List, unspaced: &List| {
        let one = |e| bare.strip_suffix(e).filter(|rest: &&str| rest.is_empty() || rest.ends_with(' '));
        let many = |e| bare.strip_suffix(e);
        spaced.all().filter_map(one).chain(unspaced.all().filter_map(many)).min_by_key(|r| r.len())
    };
    let looked = || first(&LOOKS, &LOOKS_UNSPACED).or_else(|| last(&LOOKS_LAST, &LOOKS_LAST_UNSPACED));
    // What it begins with isn't joined to anything.
    let alone = |rest: &str| !JOINS.has(&format!(" {} ", rest.trim())) && !JOINS_UNSPACED.holds(rest);
    let shown = [first(&SHOWS, &SHOWS_UNSPACED), last(&SHOWS_LAST, &SHOWS_LAST_UNSPACED)];
    let known = |rest: &str| rest.is_empty() || SHOWN.is(rest);
    looked().is_some_and(alone) || shown.into_iter().flatten().any(known)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_and_showing() {
        for name in [
            " view the order ",
            " show ",
            " show grid ",
            " nach oben anzeigen ",
            " 자세히 보기 ",
            " 显示更多 ",
        ] {
            assert!(shows(name), "{name}");
        }
        for name in [
            " show interest ",
            " show me as online ",
            " view and pay ",
            " schaden anzeigen ",
            " 체험해보기 ",
            " 스팸으로 표시 ",
            " preview then send ",
            " showing ",
        ] {
            assert!(!shows(name), "{name}");
        }
    }
}
