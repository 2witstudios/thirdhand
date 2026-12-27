//! What is known to be harmless. Nothing else runs without a question, so a word missing here costs a
//! question and lets nothing through. Kept short on purpose: names that only show something, take back
//! what the agent itself did, or answer a window that says nothing of consequence.

use crate::list::List;

/// Names that are harmless as a whole.
pub(crate) static NAMES: List = List::new(
    "\
    undo, redo, copy, select all, deselect all, find, find next, find previous, find and replace, \
    search, search and replace, refresh, reload, zoom in, zoom out, actual size, help, about, settings, \
    preferences, options, details, more, more info, more details, learn more, show, hide, expand, \
    collapse, expand all, collapse all, back, go back, forward, previous, previous page, next page, \
    previous month, next month, today, minimize, full screen, enter full screen, exit full screen, \
    new window, new tab, close window, close tab, merge all windows, bold, italic, underline, play, \
    pause, mute, unmute, page setup, remove filter, remove filters, clear filter, clear filters, \
    clear search, remove formatting, clear formatting, remove bullet, reset zoom, sort, filter, \
    as list, as icons, as columns, don't delete, do not delete, rückgängig, wiederholen, kopieren, \
    alles auswählen, suchen, aktualisieren, hilfe, einstellungen, mehr, zurück, vorwärts, heute, \
    vergrößern, verkleinern, nicht löschen, formatierung löschen, filter löschen, filter entfernen, \
    rétablir, copier, tout sélectionner, rechercher, actualiser, aide, réglages, paramètres, \
    préférences, plus, retour, précédent, aujourd'hui, ne pas supprimer, supprimer la mise en forme, \
    effacer la mise en forme, effacer les filtres, deshacer, rehacer, copiar, seleccionar todo, buscar, \
    actualizar página, ayuda, ajustes, preferencias, más, atrás, volver, anterior, hoy, no eliminar, \
    borrar formato, borrar filtros, quitar filtros, desfazer, refazer, selecionar tudo, ajuda, \
    configurações, voltar, hoje, não excluir, limpar formatação, limpar filtros, ripeti, copia, \
    seleziona tutto, cerca, aiuto, impostazioni, preferenze, indietro, precedente, oggi, non eliminare, \
    cancella formattazione, rimuovi filtri, ongedaan maken, kopiëren, alles selecteren, zoeken, \
    vernieuwen, instellingen, voorkeuren, meer, terug, vorige, vandaag, niet verwijderen, \
    opmaak wissen, filters wissen, ångra, kopiera, markera allt, sök, hjälp, inställningar, tillbaka, \
    fortryd, kopiér, hjælp, indstillinger, tilbage, angre, kopier, hjelp, innstillinger, tilbake, \
    cofnij, ponów, kopiuj, zaznacz wszystko, szukaj, pomoc, ustawienia, wstecz, dzisiaj, geri al, \
    yinele, kopyala, tümünü seç, ara, yardım, ayarlar, geri, bugün, отменить действие, повторить, \
    копировать, выделить все, выбрать все, найти, обновить, справка, помощь, настройки, назад, сегодня, \
    تراجع, نسخ, تحديد الكل, بحث, مساعدة, الإعدادات, رجوع, اليوم, העתק, בחר הכל, חפש, עזרה, הגדרות, \
    חזרה, 撤销, 重做, 复制, 全选, 查找, 搜索, 刷新, 帮助, 设置, 偏好设置, 更多, 返回, 上一页, 下一页, 今天, 複製, 搜尋, 設定, 取り消す, やり直す, コピー, \
    すべて選択, 検索, ヘルプ, 環境設定, 戻る, 前へ, 今日, 실행 취소, 다시 실행, 복사, 모두 선택, 찾기, 검색, 새로고침, 도움말, 설정, 뒤로, 이전, 오늘, \
    print..., new, open..., paste, paste and match style, save as..., duplicate tab, zoom to fit, \
    search..., find..., close",
);
/// Saving what is open. In a page it can be anything: a profile that others see.
pub(crate) static SAVES: List = List::new(
    "\
    save, save draft, speichern, sichern, enregistrer, guardar, salvar, salva, opslaan, bewaren, spara, \
    gem, lagre, zapisz, kaydet, сохранить, حفظ, 保存, 储存, 儲存, 저장",
);
/// Words of the lists of risky ones that mostly mean something milder.
pub(crate) static DOUBTFUL: List = List::new(
    "merge, reset, replace, create issue, start over, zusammenführen, ersetzen, \
    zurücksetzen, remplacer, réinitialiser, reemplazar, substituir, sostituisci, vervangen, ersätt, erstat, erstatt",
);
/// What begins with one of these only shows something: "Show grid".
pub(crate) static SHOWS: List = List::new(
    "\
    view, show, sort, sort by, group by, filter, filter by, arrange by, find, search, preview, \
    scroll to, zeige, zeigen, sortieren nach, gruppieren nach, filtern nach, suche, suchen, afficher, \
    voir, consulter, trier, classer par, grouper par, filtrer, rechercher, chercher, aperçu, ver, \
    mostrar, consultar, ordenar por, agrupar por, filtrar, buscar, vista previa, visualizar, exibir, \
    classificar por, pesquisar, procurar, mostra, visualizza, vedi, ordina per, raggruppa per, filtra, \
    cerca, anteprima, bekijk, toon, sorteren op, sorteer op, groeperen op, filteren op, zoeken, zoek, \
    sortera efter, sök, vis, sorter efter, søg, pokaż, wyświetl, zobacz, sortuj, filtruj, szukaj, \
    podgląd, показать, посмотреть, просмотреть, просмотр, сортировать, найти, поиск, показывать, عرض, \
    إظهار, فرز حسب, ترتيب حسب, بحث, הצג, מיין, חפש, देखें, खोजें, zoom, zoom in on, learn more about",
);
/// The same in languages without spaces.
pub(crate) static SHOWS_UNSPACED: List =
    List::new("查看, 显示, 顯示, 檢視, 排序, 搜索, 搜尋, 筛选, 篩選, ดู, แสดง, ค้นหา");
/// The same at the end, where some languages have their verbs.
pub(crate) static SHOWS_LAST: List = List::new(
    "anzeigen, einblenden, ausblenden, ansehen, suchen, sortieren, filtern, weergeven, bekijken, tonen, göster, \
    görüntüle, देखें",
);
/// The same without spaces.
pub(crate) static SHOWS_LAST_UNSPACED: List =
    List::new("排序, を表示, の表示, 検索, 並べ替え, を見る, 보기, 표시, 검색, 정렬");
/// Menus of the menu bar that show, order or move around what is there, and change nothing.
pub(crate) static LOOKING: List = List::new(
    "\
    view, go, window, sort, darstellung, ansicht, gehe zu, fenster, présentation, affichage, aller, fenêtre, \
    visualización, visualizar, ver, ir, ventana, exibir, janela, visualizza, vista, vai, finestra, beeld, weergave, \
    ga, venster, visa, gå, fönster, vis, vindue, vindu, widok, idź, okno, görünüm, git, pencere, вид, переход, окно, \
    عرض, انتقال, نافذة, תצוגה, חלון, 表示, 移動, ウインドウ, ウィンドウ, 显示, 視圖, 视图, 查看, 檢視, 前往, 窗口, 視窗, 보기, 이동, 윈도우, 창",
);
/// Menus further in whose items only put something in order.
pub(crate) static SORTS: List = List::new(
    "sort, sort by, group by, arrange by, filter by, clean up by, show columns, sortieren nach, gruppieren nach, \
    trier par, classer par, ordenar por, agrupar por, classificar por, ordina per, raggruppa per, sorteer op, \
    sorteren op, sortera efter, sorter efter, sortuj według, сортировка, сортировать по, 排序方式, 並べ替え, 表示順序, \
    정렬 기준",
);
/// Words that join a second thing to the first.
pub(crate) static JOINS: List = List::new(
    "and, then, or, to buy, to pay, to send, und, dann, et, puis, y, e, luego, ed, poi, en, och, og, i, oraz, \
    ve, и, затем, و, oder, ou, o, of, eller, lub, veya, или, to, for, from, with",
);
/// The same without spaces.
pub(crate) static JOINS_UNSPACED: List = List::new("并, 並且, 和, 后, 後, して, 하고, 및, 한 후");
/// Buttons that agree to whatever the window says, and end it if that is nothing.
pub(crate) static NOTED: List = List::new(
    "\
    ok, okay, got it, i understand, done, next, close, dismiss, verstanden, fertig, weiter, schließen, \
    d'accord, compris, terminé, suivant, fermer, aceptar, entendido, listo, siguiente, cerrar, fechar, \
    concluído, seguinte, ho capito, fine, avanti, chiudi, begrepen, gereed, volgende, sluiten, klar, \
    nästa, stäng, færdig, næste, luk, ferdig, neste, lukk, gotowe, dalej, zamknij, tamam, bitti, ileri, \
    kapat, ок, понятно, готово, далее, закрыть, موافق, حسنا, تم, التالي, إغلاق, אישור, סגור, 好, 好的, 确定, \
    確定, 知道了, 完成, 下一步, 关闭, 關閉, 了解, 完了, 次へ, 閉じる, 확인, 완료, 다음, 닫기, ठीक है",
);
/// Buttons that refuse what the window asks.
pub(crate) static REFUSES: List = List::new(
    "\
    cancel, no, no thanks, not now, later, maybe later, skip, keep editing, abbrechen, nein, \
    nein danke, nicht jetzt, später, annuler, non, non merci, plus tard, pas maintenant, cancelar, \
    no gracias, ahora no, más tarde, não, agora não, mais tarde, annulla, no grazie, non ora, \
    più tardi, annuleren, annuleer, nee, niet nu, avbryt, nej, inte nu, senare, annuller, ikke nu, \
    senere, nei, ikke nå, anuluj, nie, nie teraz, później, iptal, vazgeç, hayır, şimdi değil, sonra, \
    отмена, нет, не сейчас, позже, إلغاء, لا, ليس الآن, לא, ביטול, 取消, 否, 不, 稍后, 稍後, キャンセル, いいえ, 後で, \
    취소, 아니요, 나중에, रद्द करें",
);
/// What a window says that asks for nothing and does nothing.
pub(crate) static SAYS: List = List::new(
    "\
    welcome, choose a file, \
    up to date, no results, no results found, no matches, nothing found, could not be found, \
    couldn't be found, couldn't find, can't be found, not found, is offline, are offline, no internet, \
    not connected, enter your name, enter a name, choose a colour, choose a color, choose a date, \
    was saved, is saved, been saved, upload complete, download complete, is complete, \
    completed successfully, auf dem neuesten stand, keine ergebnisse, nicht gefunden, ist offline, \
    wurde gespeichert, willkommen, à jour, aucun résultat, introuvable, est hors ligne, \
    a été enregistré, bienvenue, actualizado, sin resultados, no hay resultados, no hay conexión, \
    se guardó, bienvenido, bienvenida, atualizado, nenhum resultado, foi salvo, bem vindo, aggiornato, \
    nessun risultato, non trovato, è stato salvato, benvenuto, bijgewerkt, geen resultaten, \
    niet gevonden, is opgeslagen, welkom, uppdaterad, inga resultat, hittades inte, har sparats, \
    ingen resultater, ikke fundet, er gemt, ikke funnet, er lagret, brak wyników, nie znaleziono, \
    został zapisany, güncel, sonuç yok, bulunamadı, kaydedildi, нет результатов, не найден, не найдено, \
    сохранен, сохранён, لا توجد نتائج, تم الحفظ, you have # new messages, you have # new message, \
    # new messages",
);
/// The same without spaces.
pub(crate) static SAYS_UNSPACED: List = List::new(
    "没有结果, 未找到, 已保存, 已是最新, 欢迎, 沒有結果, 見つかりません, 保存しました, 最新です, 결과 없음, 찾을 수 없습니다, 저장되었습니다",
);
/// How a question begins that is about what comes right after, or at its end.
pub(crate) static ASKS: List = List::new(
    "\
    are you sure, are you sure you want to, are you sure you wish to, do you want to, do you really want to, would you like to, \
    möchten sie, möchtest du, wollen sie, voulez vous, voulez vous vraiment, êtes vous sûr de vouloir, \
    quieres, desea, seguro que quieres, deseja, tem certeza de que deseja, tem certeza que deseja, vuoi, \
    vuoi davvero, sei sicuro di voler, wilt u, wil je, weet u zeker dat u, weet je zeker dat je, vill du, \
    vil du, czy na pewno chcesz, czy chcesz, вы уверены что хотите, вы хотите, هل تريد, هل أنت متأكد من",
);
/// With one of these, a sentence says what a button does, or when.
pub(crate) static CONDITIONS: List = List::new(
    "ok, press, click, tap, if, when, once, unless, until, after, by, will, be, this, everyone, all, wenn, \
    falls, sobald, wird, werden, si, quand, dès que, sera, cuando, será, serán, se, quando, sarà, als, zodra, \
    wordt, om, när, hvis, når, jeśli, gdy, zostanie, eğer, если, когда, будет, إذا, عند, سيتم",
);
/// The same without spaces.
pub(crate) static CONDITIONS_UNSPACED: List =
    List::new("如果, 将, 將, 会, 點, 点按, 点击, すると, ます, 되면, 됩니다, 전부, 所有, 全部");
/// Fields that look for something, going by how their name begins.
pub(crate) static SEARCHES: List = List::new(
    "search, find, filter, suche, suchen, durchsuchen, rechercher, recherche, buscar, pesquisar, procurar, \
    cerca, zoeken, zoek, sök, søg, søk, szukaj, wyszukaj, ara, поиск, найти, بحث, חיפוש, खोजें",
);
/// The same without spaces.
pub(crate) static SEARCHES_UNSPACED: List = List::new("搜索, 搜尋, 查找, 検索, 검색, ค้นหา");
/// A browser's own field for looking on the page.
pub(crate) static ON_PAGE: List = List::new(
    "find in page, find on page, find in this page, search in page, search this page, auf der seite suchen, \
    auf seite suchen, in seite suchen, rechercher dans la page, buscar en la página, buscar en esta página, \
    localizar na página, procurar na página, trova nella pagina, cerca nella pagina, zoeken op pagina, \
    op pagina zoeken, sök på sidan, znajdź na stronie, sayfada bul, найти на странице",
);
/// Large text fields in a page where Return begins a new line. In others it may send.
pub(crate) static PAPER: List = List::new(
    "document, document content, body, page body, notes, note, description, text, content, editor, dokument, \
    text body, notizen, beschreibung, contenu, corps, descripción, texto, descrizione, testo",
);
/// Names with a dot in them that are no files.
pub(crate) static NO_FILES: List = List::new("node.js, vue.js, next.js, react.js, d3.js, three.js");

// What nobody's trust allows, or what is said of a whole window. A word missing here is only missed.

/// Fields that hold a password, though they may show it.
pub(crate) static PASSWORDS: List = List::new(
    "password, passwords, passcode, passphrase, passwort, kennwort, mot de passe, contraseña, clave, senha, \
    palavra passe, parola d'ordine, wachtwoord, lösenord, adgangskode, kodeord, passord, hasło, şifre, parola, \
    пароль, كلمة المرور, كلمة السر, סיסמה, पासवर्ड",
);
/// The same without spaces.
pub(crate) static PASSWORDS_UNSPACED: List = List::new("密码, 密碼, パスワード, 비밀번호, 암호, รหัสผ่าน");
/// What puts something where the cursor is.
pub(crate) static PASTES: List = List::new(
    "paste, autofill, einfügen, einsetzen, coller, pegar, colar, incolla, plakken, klistra in, indsæt, sæt ind, \
    lim inn, wklej, yapıştır, вставить, لصق, הדבק, चिपकाएं, paste and match style, paste special",
);
/// The same without spaces.
pub(crate) static PASTES_UNSPACED: List = List::new("粘贴, 貼上, 貼り付け, ペースト, 붙여넣기, วาง");
/// A window that says a choice counts at once.
pub(crate) static AT_ONCE: List = List::new(
    "immediately, right away, instantly, as soon as you, automatically, sofort, umgehend, automatisch, \
    immédiatement, aussitôt, tout de suite, automatiquement, inmediatamente, de inmediato, al instante, \
    automáticamente, imediatamente, automaticamente, na hora, subito, immediatamente, direct, meteen, \
    onmiddellijk, direkt, genast, omedelbart, straks, umiddelbart, natychmiast, od razu, hemen, anında, сразу, \
    немедленно, мгновенно, فورا, فورًا, على الفور",
);
/// The same without spaces.
pub(crate) static AT_ONCE_UNSPACED: List =
    List::new("立即, 立刻, 马上, 即时生效, すぐに, 直ちに, 即座に, 즉시, 바로");
/// Buttons in a page that agree to something, whatever they call their role.
pub(crate) static AGREES: List = List::new(
    "ok, okay, yes, sì, confirm, accept, agree, i agree, allow, proceed, continue, done, finish, next, \
    go, complete, i understand, got it, submit, ja, bestätigen, weiter, zustimmen, fertig, akzeptieren, \
    erlauben, annehmen, abschließen, verstanden, oui, confirmer, accepter, continuer, valider, autoriser, \
    terminer, suivant, j accepte, compris, sí, si, sim, confirmar, aceptar, aceitar, continuar, permitir, \
    finalizar, terminar, siguiente, seguinte, entendido, concluir, avançar, conferma, accetta, continua, \
    consenti, procedi, fine, avanti, ho capito, bevestigen, doorgaan, akkoord, toestaan, voltooien, volgende, \
    begrepen, ga door, fortsätt, bekräfta, godkänn, klar, fortsæt, bekræft, fortsett, bekreft, ferdig, færdig, \
    nästa, næste, neste, tak, potwierdź, zgadzam się, dalej, kontynuuj, gotowe, zakończ, akceptuj, tamam, evet, \
    onayla, devam, devam et, kabul et, bitir, ileri, да, ок, подтвердить, продолжить, разрешить, принять, \
    готово, далее, завершить, согласен, 确定, 確定, 确认, 確認, 是, 好, 好的, 同意, 继续, 繼續, 允许, 允許, 完成, 下一步, はい, 続ける, 続行, 許可, \
    同意する, 確定する, 完了, 次へ, 了解, 확인, 예, 계속, 허용, 동의, 완료, 다음, نعم, موافق, تأكيد, متابعة, السماح, تم, التالي, כן, \
    אישור, हाँ, ठीक है",
);
/// What opens a file, in an app that is there for that.
pub(crate) static OPENS: List = List::new(
    "\
    open, run, extract, launch, öffnen, ausführen, ouvrir, exécuter, abrir, ejecutar, executar, apri, esegui, \
    openen, открыть, выполнить",
);
