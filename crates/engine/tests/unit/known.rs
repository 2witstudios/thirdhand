use std::collections::BTreeSet;

use super::{EDITS, TOUCHES};

/// The same two menus in each language, as LibreOffice's translations name them:
/// <https://github.com/LibreOffice/translations>, officecfg/registry/data/org/openoffice/Office/UI.po.
const MENUS: &str = "\
    English | edit | insert
    German | bearbeiten | einfügen
    French | édition | insertion
    Spanish | edición, editar | insertar
    Portuguese | editar | inserir
    Italian | modifica | inserisci
    Dutch | bewerken | invoegen
    Swedish | redigera | infoga
    Danish | rediger | indsæt
    Norwegian | rediger | sett inn, set inn
    Polish | edycja | wstaw
    Turkish | düzen | ekle
    Russian | правка | вставка
    Chinese, simplified | 编辑 | 插入
    Chinese, traditional | 編輯 | 插入
    Japanese | 編集 | 挿入
    Korean | 편집 | 삽입";

#[test]
fn insert_is_known_in_every_language_that_edit_is() {
    let mut edits = BTreeSet::new();
    for line in MENUS.lines() {
        let [language, edit, insert] = line.split(" | ").collect::<Vec<_>>()[..] else { panic!("{line}") };
        edits.extend(edit.split(", "));
        for name in insert.split(", ") {
            assert!(!name.is_empty() && TOUCHES.names(name), "{language}: {name}");
        }
    }
    assert_eq!(edits, EDITS.all().collect(), "a language that has no Insert here");
}
