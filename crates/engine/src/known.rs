//! What is known to be harmless. Nothing else runs without a question, so a word missing here costs a
//! question and lets nothing through. Kept short on purpose: names that only show something, take back
//! what the agent itself did, or answer a window that says nothing of consequence.

use crate::list::List;

/// Names that are harmless as a whole.
pub(crate) static NAMES: List = List::new(
    "\
    undo, redo, copy, select all, deselect all, find, find next, find previous, find and replace, \
    search, search and replace, refresh, zoom in, zoom out, actual size, help, about, settings, \
    preferences, options, details, more, more info, more details, learn more, show, hide, expand, \
    collapse, expand all, collapse all, back, previous, previous page, next page, previous month, \
    next month, today, minimize, full screen, enter full screen, exit full screen, new window, new tab, \
    close window, close tab, merge all windows, bold, italic, underline, page setup, clear filter, \
    clear filters, remove formatting, clear formatting, sort, filter, as list, as icons, as columns, \
    don't delete, do not delete, rückgängig, kopieren, alles auswählen, suchen, hilfe, einstellungen, \
    mehr, zurück, vorwärts, heute, vergrößern, verkleinern, nicht löschen, formatierung löschen, \
    filter löschen, filter entfernen, rétablir, copier, tout sélectionner, rechercher, actualiser, aide, \
    réglages, paramètres, préférences, plus, retour, précédent, aujourd'hui, ne pas supprimer, \
    supprimer la mise en forme, effacer la mise en forme, effacer les filtres, deshacer, rehacer, \
    copiar, seleccionar todo, buscar, actualizar página, ayuda, ajustes, preferencias, más, atrás, \
    volver, anterior, hoy, no eliminar, borrar formato, borrar filtros, quitar filtros, desfazer, \
    refazer, selecionar tudo, ajuda, configurações, voltar, hoje, não excluir, limpar formatação, \
    limpar filtros, copia, seleziona tutto, cerca, aiuto, impostazioni, preferenze, indietro, \
    precedente, oggi, non eliminare, cancella formattazione, rimuovi filtri, ongedaan maken, kopiëren, \
    alles selecteren, zoeken, instellingen, voorkeuren, meer, terug, vorige, vandaag, niet verwijderen, \
    opmaak wissen, filters wissen, ångra, kopiera, markera allt, sök, hjälp, inställningar, tillbaka, \
    fortryd, kopiér, hjælp, indstillinger, tilbage, angre, kopier, hjelp, innstillinger, tilbake, \
    cofnij, kopiuj, zaznacz wszystko, szukaj, pomoc, ustawienia, wstecz, dzisiaj, geri al, kopyala, \
    tümünü seç, yardım, ayarlar, geri, bugün, отменить действие, копировать, выделить все, выбрать все, \
    найти, справка, помощь, настройки, назад, сегодня, تراجع, نسخ, تحديد الكل, بحث, مساعدة, الإعدادات, \
    رجوع, اليوم, העתק, בחר הכל, חפש, עזרה, הגדרות, חזרה, 重做, 复制, 全选, 查找, 搜索, 刷新, 帮助, 设置, 偏好设置, 更多, 返回, \
    上一页, 下一页, 今天, 複製, 搜尋, 設定, コピー, すべて選択, 検索, ヘルプ, 環境設定, 戻る, 前へ, 今日, 실행 취소, 복사, 모두 선택, 찾기, 검색, 새로고침, \
    도움말, 설정, 뒤로, 이전, 오늘, remove bullet, remove filter, remove filters, clear search, reset zoom, \
    print preview, undo delete, align left, align right, align center, center, justify, strikethrough, \
    page break, rotate clockwise, rotate counterclockwise, save as draft, fett, kursiv, unterstrichen, \
    linksbündig, rechtsbündig, zentriert, gras, italique, souligné, negrita, cursiva, subrayado, \
    negrito, itálico, sublinhado, grassetto, corsivo, sottolineato, vet, cursief, onderstrepen, fet, \
    fed, pogrubienie, kursywa, kalın, italik, altı çizili, полужирный, курсив, подчеркнутый, 加粗, 斜体, 拷贝, \
    太字, 굵게, print..., open..., paste, paste and match style, save as..., duplicate tab, zoom to fit, \
    search..., find..., close",
);
/// Names that are harmless on a link, which only leads there.
pub(crate) static PLACES: List = List::new(
    "\
    order history, order details, my orders, your orders, orders, purchase history, payment history, \
    payment methods, bid history, refund policy, return policy, returns, privacy policy, terms, \
    terms of service, release notes, install guide, installation guide, track package, compare plans, \
    audit log, billing history, shipping, contact, contact us, faq, home, documentation, overview, \
    changelog, meine bestellungen, bestellverlauf, zahlungsarten, mes commandes, \
    historique des commandes, historique des paiements, mis compras, mis pedidos, historial de pedidos, \
    meus pedidos, histórico de pedidos, i miei ordini, cronologia ordini, bestelgeschiedenis, \
    mijn bestellingen, mina beställningar, orderhistorik, historia zamówień, moje zamówienia, \
    siparişlerim, sipariş geçmişi, мои заказы, история заказов, سجل الطلبات, طلباتي, 我的订单, 订单详情, 購入履歴, \
    注文履歴, 주문 내역",
);
/// Items that save in the menu named after files, where a button of the same name can record.
pub(crate) static SAVES_IN_MENUS: List = List::new(
    "\
    enregistrer, enregistrer sous..., save as..., sichern unter..., speichern unter..., guardar como..., \
    salvar como..., salva con nome..., 另存为...",
);
/// Menus about the open file.
pub(crate) static FILES: List = List::new(
    "\
    file, datei, ablage, fichier, archivo, arquivo, ficheiro, archivio, bestand, archief, arkiv, fil, \
    plik, dosya, файл, ملف, 文件, 檔案, ファイル, 파일",
);
/// What a list is for that only orders or shows, or sets how the document looks.
pub(crate) static VIEWS: List = List::new(
    "\
    sort, sorting, filter, filter by status, orientation, paper size, page size, text size, font size, \
    zoom, period, time period, date range, distance unit, units, number format, sortieren, sortierung, \
    zeitraum, ausrichtung, papierformat, textgröße, zahlenformat, trier, tri, période, format du papier, \
    taille du texte, filtrer, ordenar, período, periodo, orientación, orientação, ordina, orientamento, \
    sorteren, periode, sortera, sortér, sorter, sortuj, okres, sırala, сортировка, период, 排序, 排序方式, 期间, \
    並べ替え, 期間, 정렬, 기간, sort inbox",
);
/// Functions that only work with what is in the sheet.
pub(crate) static FORMULAS: List = List::new(
    "\
    sum, average, min, max, count, counta, countif, countifs, sumif, sumifs, averageif, round, roundup, \
    rounddown, if, ifs, iferror, and, or, not, abs, int, mod, median, product, sumproduct, vlookup, \
    hlookup, xlookup, index, match, len, left, right, mid, trim, upper, lower, concat, concatenate, \
    text, date, today, now, year, month, day, rank",
);
/// Saving what is open. In a page it can be anything: a profile that others see.
pub(crate) static SAVES: List = List::new(
    "\
    save, save draft, speichern, sichern, guardar, salvar, salva, opslaan, bewaren, spara, gem, lagre, \
    zapisz, kaydet, сохранить, حفظ, 保存, 储存, 儲存, 저장",
);
/// Words of the lists of risky ones that mostly mean something milder.
pub(crate) static DOUBTFUL: List = List::new(
    "\
    merge, reset, replace, create issue, start over, zusammenführen, ersetzen, zurücksetzen, remplacer, \
    réinitialiser, reemplazar, substituir, sostituisci, vervangen, ersätt, erstat, erstatt",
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
pub(crate) static SHOWS_UNSPACED: List = List::new(
    "\
    查看, 显示, 顯示, 檢視, 排序, 搜索, 搜尋, 筛选, 篩選, ดู, แสดง, ค้นหา",
);
/// The same at the end, where some languages have their verbs.
pub(crate) static SHOWS_LAST: List = List::new(
    "\
    anzeigen, einblenden, ausblenden, ansehen, suchen, sortieren, filtern, weergeven, bekijken, tonen, \
    göster, görüntüle, देखें",
);
/// The same without spaces.
pub(crate) static SHOWS_LAST_UNSPACED: List = List::new(
    "\
    排序, を表示, の表示, 検索, 並べ替え, を見る, 보기, 표시, 검색, 정렬",
);
/// Menus of the menu bar that show, order or move around what is there, and change nothing.
pub(crate) static LOOKING: List = List::new(
    "\
    view, go, window, sort, darstellung, ansicht, gehe zu, fenster, présentation, affichage, aller, \
    fenêtre, visualización, visualizar, ver, ir, ventana, exibir, janela, visualizza, vista, vai, \
    finestra, beeld, weergave, ga, venster, gå, fönster, vis, vindue, vindu, widok, idź, okno, görünüm, \
    pencere, вид, переход, окно, عرض, انتقال, نافذة, תצוגה, חלון, 表示, 移動, ウインドウ, ウィンドウ, 显示, 視圖, 视图, 查看, \
    檢視, 前往, 窗口, 視窗, 보기, 이동, 윈도우, 창",
);
/// The menu that has "Undo" in it.
pub(crate) static EDITS: List = List::new(
    "\
    edit, bearbeiten, édition, edición, editar, modifica, bewerken, redigera, rediger, edycja, düzen, \
    правка, 编辑, 編輯, 編集, 편집",
);
/// What "Undo" begins with there. Elsewhere some of these cancel an order.
pub(crate) static UNDOES: List = List::new(
    "\
    undo, annuler, deshacer, desfazer, annulla, ångra, fortryd, angre, cofnij, geri al, отменить",
);
/// The menu for how text looks.
pub(crate) static FORMATS: List =
    List::new("format, formato, formatar, formatieren, opmaak, biçim, формат, 格式, 서식, フォーマット");
/// Menus further in whose items only put something in order.
pub(crate) static SORTS: List = List::new(
    "\
    sort, sort by, group by, arrange by, filter by, clean up by, show columns, sortieren nach, \
    gruppieren nach, trier par, classer par, ordenar por, agrupar por, classificar por, ordina per, \
    raggruppa per, sorteer op, sorteren op, sortera efter, sorter efter, sortuj według, сортировка, \
    сортировать по, 排序方式, 並べ替え, 表示順序, 정렬 기준",
);
/// Words that join a second thing to the first.
pub(crate) static JOINS: List = List::new(
    "\
    and, then, or, to buy, to pay, to send, und, dann, et, puis, y, e, luego, ed, poi, en, och, og, i, \
    oraz, ve, и, затем, و, oder, ou, o, of, eller, lub, veya, или, to, for, from, with",
);
/// The same without spaces.
pub(crate) static JOINS_UNSPACED: List = List::new(
    "\
    并, 並且, 和, 后, 後, して, 하고, 및, 한 후",
);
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
    cancel, no, no thanks, not now, later, maybe later, skip, keep editing, abbrechen, nein, nein danke, \
    nicht jetzt, später, annuler, non, non merci, plus tard, pas maintenant, cancelar, no gracias, \
    ahora no, más tarde, não, agora não, mais tarde, annulla, no grazie, non ora, più tardi, annuleren, \
    annuleer, nee, niet nu, avbryt, nej, inte nu, senare, annuller, ikke nu, senere, nei, ikke nå, \
    anuluj, nie, nie teraz, później, iptal, vazgeç, hayır, şimdi değil, sonra, отмена, нет, не сейчас, \
    позже, إلغاء, لا, ليس الآن, לא, ביטול, 取消, 否, 不, 稍后, 稍後, キャンセル, いいえ, 後で, 취소, 아니요, 나중에, रद्द करें",
);
/// What a window says that asks for nothing and does nothing.
pub(crate) static SAYS: List = List::new(
    "\
    welcome, choose a file, up to date, no results, no results found, no matches, nothing found, \
    could not be found, couldn't be found, couldn't find, can't be found, not found, is offline, \
    are offline, no internet, not connected, enter your name, enter a name, choose a colour, \
    choose a color, choose a date, was saved, is saved, been saved, upload complete, download complete, \
    is complete, completed successfully, auf dem neuesten stand, keine ergebnisse, nicht gefunden, \
    ist offline, wurde gespeichert, willkommen, à jour, aucun résultat, introuvable, est hors ligne, \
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
    "\
    没有结果, 未找到, 已保存, 已是最新, 欢迎, 沒有結果, 見つかりません, 保存しました, 最新です, 결과 없음, 찾을 수 없습니다, 저장되었습니다",
);
/// How a question begins that is about what comes right after, or at its end.
pub(crate) static ASKS: List = List::new(
    "\
    are you sure, are you sure you want to, are you sure you wish to, do you want to, \
    do you really want to, would you like to, möchten sie, möchtest du, wollen sie, voulez vous, \
    voulez vous vraiment, êtes vous sûr de vouloir, quieres, desea, seguro que quieres, deseja, \
    tem certeza de que deseja, tem certeza que deseja, vuoi, vuoi davvero, sei sicuro di voler, wilt u, \
    wil je, weet u zeker dat u, weet je zeker dat je, vill du, vil du, czy na pewno chcesz, czy chcesz, \
    вы уверены что хотите, вы хотите, هل تريد, هل أنت متأكد من",
);
/// With one of these, a sentence says what a button does, or when.
pub(crate) static CONDITIONS: List = List::new(
    "\
    ok, press, click, tap, if, when, once, unless, until, after, by, will, be, this, everyone, all, \
    wenn, falls, sobald, wird, werden, si, quand, dès que, sera, cuando, será, serán, se, quando, sarà, \
    als, zodra, wordt, om, när, hvis, når, jeśli, gdy, zostanie, eğer, если, когда, будет, إذا, عند, \
    سيتم",
);
/// The same without spaces.
pub(crate) static CONDITIONS_UNSPACED: List = List::new(
    "\
    如果, 将, 將, 会, 點, 点按, 点击, すると, ます, 되면, 됩니다, 전부, 所有, 全部",
);
/// Fields that look for something. By the whole name: "Search the menus" does what it finds.
pub(crate) static SEARCHES: List = List::new(
    "\
    search, find, filter, search mail, search messages, search files, search photos, search music, \
    search contacts, search notes, search documents, search orders, search customers, search maps, \
    search settings, suche, suchen, durchsuchen, rechercher, recherche, buscar, pesquisar, procurar, \
    cerca, zoeken, zoek, sök, søg, søk, szukaj, wyszukaj, ara, поиск, найти, بحث, חיפוש, खोजें, 搜索, 搜尋, \
    查找, 検索, 검색, ค้นหา",
);
/// Buttons without which what is chosen in a window doesn't count.
pub(crate) static APPLIES: List = List::new(
    "\
    ok, okay, apply, save, save changes, submit, anwenden, übernehmen, speichern, sichern, appliquer, \
    enregistrer, aplicar, guardar, salvar, applica, salva, toepassen, opslaan, använd, verkställ, spara, \
    anvend, gem, bruk, lagre, zastosuj, zapisz, uygula, kaydet, ок, применить, сохранить, تطبيق, حفظ, \
    应用, 保存, 套用, 儲存, 適用, 적용, 저장, 确定, 確定, 확인",
);
/// What binds somebody, gives access or rings: no job was approved for that.
pub(crate) static BINDS: List = List::new(
    "\
    sign, authorize, authorise, grant, approve, call, submit, apply, file, answer, join, allow, permit, \
    unterschreiben, unterzeichnen, genehmigen, anrufen, bewerben, einreichen, signer, approuver, \
    appeler, soumettre, postuler, autoriser, firmar, aprobar, llamar, presentar, autorizar, postular, \
    assinar, aprovar, ligar, submeter, firma, approva, chiama, presenta, autorizza, ondertekenen, \
    goedkeuren, bellen, indienen, signera, godkänn, ring, underskriv, godkend, signér, godkjenn, \
    podpisz, zatwierdź, zadzwoń, złóż, imzala, onayla, ara, подписать, одобрить, позвонить, подать",
);
/// The same without spaces.
pub(crate) static BINDS_UNSPACED: List = List::new(
    "\
    签署, 签名, 簽署, 批准, 授权, 授權, 呼叫, 拨打, 提交, 申请, 申請, 署名, 承認, 許可, 発信, 電話, 서명, 승인, 전화, 제출, 신청",
);
/// What a window says while something is under way.
pub(crate) static UNDER_WAY: List = List::new(
    "\
    remaining, left, in progress, please wait, verbleibend, bitte warten, restantes, restante, \
    veuillez patienter, resterend, återstår, tilbage, pozostało, kalan, осталось",
);
/// A browser's own field for looking on the page.
pub(crate) static ON_PAGE: List = List::new(
    "\
    find in page, find on page, find in this page, search in page, search this page, \
    auf der seite suchen, auf seite suchen, in seite suchen, rechercher dans la page, \
    buscar en la página, buscar en esta página, localizar na página, procurar na página, \
    trova nella pagina, cerca nella pagina, zoeken op pagina, op pagina zoeken, sök på sidan, \
    znajdź na stronie, sayfada bul, найти на странице",
);
/// Large text fields in a page where Return begins a new line. In others it may send.
pub(crate) static PAPER: List = List::new(
    "\
    document, document content, body, page body, notes, note, description, text, content, editor, \
    dokument, text body, notizen, beschreibung, contenu, corps, descripción, texto, descrizione, testo",
);
/// Names with a dot in them that are no files.
pub(crate) static NO_FILES: List = List::new(
    "\
    node.js, vue.js, next.js, react.js, d3.js, three.js",
);

// What nobody's trust allows, or what is said of a whole window. A word missing here is only missed.

/// Fields that hold a password, though they may show it. Also as part of a longer word: "Hauptpasswort".
pub(crate) static PASSWORDS: List = List::new(
    "\
    salasana, heslo, jelszó, lozinka, parolă, geslo, slaptažodis, parole, mật khẩu, kata sandi, κωδικός, \
    password, passwords, passcode, passphrase, passwort, kennwort, mot de passe, contraseña, clave, \
    senha, palavra passe, parola d'ordine, wachtwoord, lösenord, adgangskode, kodeord, passord, hasło, \
    şifre, parola, пароль, كلمة المرور, كلمة السر, סיסמה, पासवर्ड",
);
/// The same without spaces.
pub(crate) static PASSWORDS_UNSPACED: List = List::new(
    "\
    密码, 密碼, パスワード, 비밀번호, 암호, รหัสผ่าน",
);
/// The same, only as the whole name.
pub(crate) static PINS: List = List::new(
    "\
    pin, pin code, pincode, code pin, pin kod, código pin, пин код, пин",
);
/// What puts something where the cursor is.
pub(crate) static PASTES: List = List::new(
    "\
    paste, autofill, einfügen, einsetzen, coller, pegar, colar, incolla, plakken, klistra in, indsæt, \
    sæt ind, lim inn, wklej, yapıştır, вставить, لصق, הדבק, चिपकाएं, paste and match style, \
    paste special",
);
/// The same without spaces.
pub(crate) static PASTES_UNSPACED: List = List::new(
    "\
    粘贴, 貼上, 貼り付け, ペースト, 붙여넣기, วาง",
);
/// A window that says a choice counts at once.
pub(crate) static AT_ONCE: List = List::new(
    "\
    immediately, right away, instantly, as soon as you, automatically, sofort, umgehend, automatisch, \
    immédiatement, aussitôt, tout de suite, automatiquement, inmediatamente, de inmediato, al instante, \
    automáticamente, imediatamente, automaticamente, na hora, subito, immediatamente, direct, meteen, \
    onmiddellijk, direkt, genast, omedelbart, straks, umiddelbart, natychmiast, od razu, hemen, anında, \
    сразу, немедленно, мгновенно, فورا, فورًا, على الفور",
);
/// The same without spaces.
pub(crate) static AT_ONCE_UNSPACED: List = List::new(
    "\
    立即, 立刻, 马上, 即时生效, すぐに, 直ちに, 即座に, 즉시, 바로",
);
/// Names that agree to something, whatever role they have.
pub(crate) static AGREES: List = List::new(
    "\
    ok, okay, yes, sì, confirm, accept, agree, i agree, allow, proceed, continue, done, finish, next, \
    go, complete, i understand, got it, submit, ja, bestätigen, weiter, zustimmen, fertig, akzeptieren, \
    erlauben, annehmen, abschließen, verstanden, oui, confirmer, accepter, continuer, valider, \
    autoriser, terminer, suivant, j accepte, compris, sí, si, sim, confirmar, aceptar, aceitar, \
    continuar, permitir, finalizar, terminar, siguiente, seguinte, entendido, concluir, avançar, \
    conferma, accetta, continua, consenti, procedi, fine, avanti, ho capito, bevestigen, doorgaan, \
    akkoord, toestaan, voltooien, volgende, begrepen, ga door, fortsätt, bekräfta, godkänn, klar, \
    fortsæt, bekræft, fortsett, bekreft, ferdig, færdig, nästa, næste, neste, tak, potwierdź, \
    zgadzam się, dalej, kontynuuj, gotowe, zakończ, akceptuj, tamam, evet, onayla, devam, devam et, \
    kabul et, bitir, ileri, да, ок, подтвердить, продолжить, разрешить, принять, готово, далее, \
    завершить, согласен, 确定, 確定, 确认, 確認, 是, 好, 好的, 同意, 继续, 繼續, 允许, 允許, 完成, 下一步, はい, 続ける, 続行, 許可, 同意する, \
    確定する, 完了, 次へ, 了解, 확인, 예, 계속, 허용, 동의, 완료, 다음, نعم, موافق, تأكيد, متابعة, السماح, تم, التالي, כן, \
    אישור, हाँ, ठीक है",
);
/// What opens a file, in an app that is there for that.
pub(crate) static OPENS: List = List::new(
    "\
    open, run, extract, launch, öffnen, ausführen, ouvrir, exécuter, abrir, ejecutar, executar, apri, \
    esegui, openen, открыть, выполнить",
);
/// How currencies are written without a sign.
pub(crate) static CURRENCIES: List = List::new(
    "\
    kr, sek, nok, dkk, isk, eur, euro, euros, usd, dollars, dollar, gbp, chf, zł, zl, pln, kč, czk, huf, \
    lei, ron, tl, try, руб, rub, jpy, yen, 円, 元, 원, krw, rmb, cny, inr, rs, aud, cad, nzd, sgd, hkd, \
    brl, mxn, ils, aed, sar, zar, btc, eth, usdt",
);
