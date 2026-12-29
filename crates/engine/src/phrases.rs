//! Phrases in which a risky word isn't one, and what a window says before something is lost. They only decide
//! what a question is called, and whether choosing a row, tab or option asks.

use crate::list::List;
use crate::risk::Risk::{self, Delete, Install, Pay, Publish, Send, Share};

/// What a window says of a step that its button only agrees to, besides the words of [`crate::words`].
pub(crate) const AROUND: &[(Risk, &str)] = &[
    // Somebody gets in, or a program does.
    (Share, "full access"),
    (
        Delete,
        "deleted, removed, erased, lost, permanently, can't be undone, cannot be undone, irreversible, unsaved changes, discarded, will be cleared, overwritten, wiped, destroyed, terminated, uninstalled, already exists, \
        gelöscht, entfernt, endgültig, unwiderruflich, nicht rückgängig, verloren, verworfen, überschrieben, zurückgesetzt, gekündigt, \
        supprimé*, définitivement, irréversible, effacé*, perdu*, écrasé*, résilié*, eliminad*, permanentemente, borrad*, perderá*, no se puede deshacer, descartad*, \
        excluíd*, apagad*, removid*, perdid*, não pode ser desfeita, definitivamente, eliminat*, irreversibile, cancellat*, rimoss*, perse, \
        verwijderd, gewist, definitief, verloren gaan, usunięt*, trwale, utracone, nieodwracaln*, raderas, tas bort, kan inte ångras, slettes, fjernes, kan ikke fortrydes, kan ikke angres, \
        silinecek, silinsin, kalıcı, geri alınamaz, silmek, навсегда, безвозвратно, потерян*, سيتم حذف, نهائيا, لا يمكن التراجع",
    ),
    (
        Pay,
        "charged, billed, per month, per year, a month, a year, will pay, will cost, total due, amount due, debited, non refundable, belastet, abgebucht, kostenpflichtig, débité*, facturé*, prélevé*, cobrar*, cobrad*, addebitat*, addebito, \
        afgeschreven, in rekening, obciążon*, debiteras, tahsil, списан*, سيتم خصم",
    ),
    (
        Send,
        "will be sent, be sent to, will be shared, be shared with, will be submitted, will be notified, will receive, will be told, will be emailed, gesendet, verschickt, benachrichtigt, geteilt, envoyé*, transmis*, partagé*, enviad*, se enviará, recevra, recevront, recibirá, recibirán, receberá, receverà, riceverà, riceveranno, erhält, erhalten, ontvangt, ontvangen, otrzyma, otrzymają, får, inviat*, condivis*, \
        verzonden, verstuurd, gedeeld, wysłan*, skickas, sendes, gönderilecek, paylaşılacak, سيتم إرسال",
    ),
    (
        Publish,
        "published, be public, become public, publicly, veröffentlicht, öffentlich, publié*, publicad*, pubblicat*, gepubliceerd, openbaar, opublikowan*, publicznie, publiceras, offentlig*, yayınlanacak, herkese açık, опубликован*, سيتم نشر",
    ),
    (
        Install,
        "installed, unknown developer, unidentified developer, make changes to your, full access, malware, installiert, installé*, instalad*, installat*, geïnstalleerd, zainstalowan*, yüklenecek, установлен*, سيتم تثبيت",
    ),
];
/// Whoever says this loses something, whatever else is said.
pub(crate) static LOSES: List = List::new(
    "\
    don't save, do not save, dont save, don't keep, do not keep, discard, without saving, \
    go to checkout, nicht speichern, nicht sichern, nicht behalten, ohne speichern, ohne zu speichern, \
    ne pas enregistrer, sans enregistrer, no guardar, sin guardar, não salvar, não guardar, sem salvar, \
    non salvare, senza salvare, niet opslaan, niet bewaren, zonder opslaan, spara inte, utan att spara, \
    gem ikke, ikke lagre, nie zapisuj, bez zapisywania, kaydetme, kaydetmeden, не сохранять, \
    без сохранения, neukládat, \
    不保存, 不存储, 不儲存, 保存しない, 保存せず, 저장 안 함, 저장 안함, 저장하지 않",
);
/// What saving is called. Refusing it loses something.
pub(crate) static SAVING: List = List::new(
    "\
    save, resume, speichern, sichern, fortsetzen, enregistrer, reprendre, guardar, reanudar, salvar, \
    retomar, salvare, riprendere, opslaan, hervatten, spara, gem, lagre, zapisać, kaydet, kaydedilsin, \
    сохранить, حفظ, \
    保存, 儲存, 저장",
);
/// What a name about a thing ends with: "Send settings".
pub(crate) static THINGS: List = List::new(
    "\
    settings, date, method, methods, type, verlauf, übersicht, einstellungen, optionen, datum, \
    instellingen, geçmişi, ayarları, listesi, tarihi, \
    日期, 明细, 详情, 詳情, 方式, 时间, 時間, 履歴, 一覧, 詳細, 設定, 日時, 日付, 方法, 내역, 기록, 설정, 목록, 날짜, 방법",
);
/// What the words of [`crate::words`] say with others around them.
pub(crate) static HARMLESS: List = List::new(
    "\
    bug report, feature request, pull request, remove bullet, undo delete, drop off, send to back, send backward, send backwards, bring forward, \
    fast forward, skip forward, go forward, forward 10 seconds, forward 15 seconds, forward 30 seconds, \
    step forward, sort order, tab order, reading order, stacking order, order by, in order, \
    order details, order history, order number, order status, order total, sign in, sign out, \
    sign language, dollar sign, plus sign, share price, market share, post code, post office, blog post, \
    next post, previous post, view post, edit post, open post, new post, save post, release notes, \
    release date, release year, press release, call history, call log, reset zoom, reset view, \
    reset filters, reset filter, reset layout, reset columns, reset rotation, remove filter, \
    remove filters, clear search, remove formatting, remove highlight, remove highlighting, remove bold, \
    remove background color, remove focus, wire transfer details, transfer history, transfer speed, \
    payment method, payment methods, payment history, pay period, pay stub, pay grade, report a view, \
    view report, open report, run report, new report, print report, monthly report, weekly report, \
    annual report, sales report, expense report, status report, report period, report title, \
    report settings, report type, daily report, view request, new request, request details, \
    request history, text wrap, block quote, blockquote, code block, new block, block style, text block, \
    message all day, trade show, trade name, merge cells, merge and center, merge layers, \
    push notifications, push up, push pin, tip of the day, show email address, email signature, \
    view email, new email, open email, read email, previous email, next email, by email, email settings, \
    work email, home email, renewal date, charge level, charge cycles, trust center, bid history, \
    bidding rules, papierkorb öffnen, papierkorb anzeigen, ouvrir la corbeille, afficher la corbeille, \
    abrir papelera, mostrar papelera, apri cestino, open prullenbak, partita firma, dove posta, \
    posta in arrivo, posta inviata, del 1, del 2, purchase history, find and replace, \
    search and replace, merge all windows, don't delete, do not delete, don't remove, don't send, \
    nicht löschen, ne pas supprimer, no eliminar, no borrar, não excluir, non eliminare, \
    niet verwijderen, ta inte bort, slet ikke, ikke slett, nie usuwaj, не удалять, \
    supprimer la mise en forme, effacer la mise en forme, effacer le filtre, effacer les filtres, \
    formatierung löschen, filter löschen, filter entfernen, borrar formato, borrar filtros, \
    quitar formato, quitar filtro, quitar filtros, limpar formatação, limpar filtros, remover filtro, \
    remover filtros, cancella formattazione, rimuovi filtro, rimuovi filtri, opmaak wissen, \
    filter wissen, filters wissen, ta bort formatering, wyczyść formatowanie, wyczyść filtry, \
    biçimlendirmeyi temizle, filtreleri temizle, очистить формат, сбросить фильтр, сбросить фильтры, \
    install guide, installation guide, date deleted, date sent, date published, purchase order, \
    purchase orders, sales orders, work orders, standing orders, refund policy, return policy, \
    cancellation policy, send receive, send receive settings, purchase date, push history, \
    upload history, donation history, send options, share options, sharing options, install options, \
    upgrade options, delivery options, payment options, shipping options, call settings, call waiting, \
    call notes, tip jar, trust level, power of sale, visa papperskorgen, visa historik, visa inköp, \
    visa skickat, \
    已发送, 已删除, 已购买, 已付款, 已发布, 已安装, 已分享, 已订阅, 已提交, 已上传, 最近删除, 购买记录, 购买历史, 购买日期, \
    订阅内容, 付款记录, 付款方式, 支付方式, 支付记录, 转账记录, 申请记录, 退款记录, 充值记录, 预约记录, 报名记录, 运行记录, \
    删除记录, 购物车, 上传记录, 发送记录, 发布日期, 公开课, 分享记录, 提交记录, 送信済み, 公開日, 支払方法, 支払い方法, 注文番号, \
    注文状況, 配信状況, 보낸 메일, 주문 번호, 결제 수단",
);
/// What the button is called that takes a chosen file, besides Open and Upload.
pub(crate) static PICKS: List = List::new(
    "\
    choose, select, choose file, choose files, select file, select files, insert, add, import, use, auswählen, wählen, \
    datei auswählen, importieren, choisir, sélectionner, importer, elegir, seleccionar, importar, escolher, \
    selecionar, scegli, seleziona, importa, kiezen, selecteren, importeren, välj, vælg, velg, wybierz, seç, выбрать, \
    اختيار, 选择, 選取, 選擇, 選択, 선택, चुनें",
);
/// What a field for a file's name is called.
pub(crate) static FILE_NAMES: List = List::new(
    "\
    file name, filename, path, go to the folder, dateiname, pfad, nom du fichier, chemin, \
    nombre de archivo, nombre del archivo, ruta, nome do arquivo, nome do ficheiro, nome file, \
    percorso, bestandsnaam, pad, filnamn, filnavn, sökväg, sti, nazwa pliku, ścieżka, dosya adı, yol, имя файла, путь, \
    اسم الملف, 文件名, 檔案名稱, ファイル名, 파일 이름",
);
/// What the button is called that prints.
pub(crate) static PRINTS: List = List::new(
    "\
    print, drucken, imprimer, imprimir, stampa, afdrukken, print out, skriv ut, udskriv, drukuj, yazdır, печать, \
    напечатать, طباعة, 打印, 列印, 印刷, 인쇄",
);
/// Buttons that a browser has of its own.
pub(crate) static BROWSERS: List = List::new(
    "\
    reload, reload this page, reload page, stop, stop loading, stop loading this page, home, downloads, show downloads, \
    history, show history, bookmarks, bookmark this page, edit bookmark, add to favorites, favorites, extensions, menu, \
    share, share this page, side panel, show side panel, hide side panel, sidebar, show sidebar, hide sidebar, profile, \
    view site information, reader view, show reader view, tab overview, search tabs, print, translate this page, \
    page menu, neu laden, seite neu laden, startseite, lesezeichen, verlauf, erweiterungen, menü, teilen, recharger, \
    accueil, historique, favoris, partager, recargar, inicio, historial, marcadores, compartir, recarregar, início, \
    favoritos, histórico, compartilhar, ricarica, cronologia, preferiti, condividi, vernieuwen, geschiedenis, \
    bladwijzers, delen",
);
/// What gets the page anew that a browser shows, whichever it is.
pub(crate) static RELOADS: List = List::new(
    "\
    reload, reload this page, reload page, refresh, neu laden, seite neu laden, recharger, recharger la page, actualiser, \
    recargar, recarregar, ricarica, vernieuwen",
);
/// What reaches every window of an app. "Exit" is one only by itself: "Exit full screen" isn't.
pub(crate) static ENDS_ALL: List = List::new(
    "\
    quit, relaunch, close all, close all windows, exit all, beenden, alle schließen, alle fenster schließen, quitter, \
    tout fermer, fermer toutes les fenêtres, salir, cerrar todo, cerrar todas las ventanas, sair, fechar tudo, esci, \
    chiudi tutto, afsluiten, alles sluiten, avsluta, afslut, avslutt, zakończ, выйти, 退出, 結束, 終了, 종료",
);
/// What opens a page of its own, and leaves the one there as it is.
pub(crate) static OPENS_ANEW: List = List::new(
    "\
    new tab, new window, neuer tab, neues fenster, nouvel onglet, nueva pestaña, nuova scheda, nova guia, nieuw tabblad",
);
/// Words in the name of a browser's field for addresses.
pub(crate) static ADDRESSES: List = List::new(
    "\
    address, url, location, website name, web address, enter address, adresse, adressleiste, adresszeile, dirección, \
    direcciones, endereço, endereços, indirizzo, indirizzi, adres, adresbalk, adress, adresfält, adresi, adresowy, \
    адрес, адресная, العنوان, כתובת, 地址, 地址栏, 網址, アドレス, 주소",
);
/// What stands before a thing and says no more than which or whose it is.
pub(crate) static WHOSE: List = List::new(
    "\
    the, a, an, my, your, our, this, der, die, das, den, dem, diese, diesen, meine, meinen, deine, deinen, ihre, ihren, \
    unsere, le, la, l, les, mon, ma, mes, ton, ta, votre, vos, notre, ce, cette, el, los, las, mi, tu, su, este, esta, \
    o, os, as, meu, minha, seu, sua, il, lo, i, mio, mia, tuo, tua, suo, questo, questa, het, de, mijn, je, jouw, uw, \
    deze, dit, min, mitt, din, ditt, moje, swoje, twoje",
);
/// How the words for confirming begin.
pub(crate) static CONFIRMS: List = List::new(
    "\
    confirm, bestätig, bestaetig, valider, vahvist, potvr, confirmați, επιβεβαί, підтвер, megerősít, אישור, أكّد, conferm, bevestig, bekräft, bekræft, bekreft, potwierd, onayla, подтвер, تأكيد, أكد, אשר, \
    xác nhận, konfirmasi, ยืนยัน, पुष्टि, 确认, 確認, 확인",
);
