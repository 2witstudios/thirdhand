//! What makes a name ordinary although a word in it isn't, and what a window says before something is lost.

use crate::risk::Risk::{self, Delete, Install, Pay, Publish, Send};

/// What a window says of a step that its button only agrees to, besides the words of [`crate::words`].
pub(crate) const AROUND: &[(Risk, &str)] = &[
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
/// What a window says of something over and done with, unless it also speaks of what [`WILL`] be.
pub(crate) const DONE: &str = "recently, se guardó, correctamente, con éxito, avec succès, com sucesso, con successo, met succes, pomyślnie, başarıyla, complete, completed, finished, was, were, has been, have been, successfully, wurde, wurden, erfolgreich, a été, a bien été, ont été, ont bien été, terminé, terminée, ha sido, han sido, completado, completada, abgeschlossen, completato, completata, concluído, concluída, voltooid, zakończono, tamamlandı, завершено, успешно, был, была, были, تم, اكتمل, se ha, se han, foi, foram, è stato, è stata, sono stati, sono state, is verzonden, has sido, został, została, zostało, har";
pub(crate) const WILL: &str = "will, be, this, cannot, can't, permanently, wird, werden, sera, seront, será, serán, serão, sarà, saranno, wordt, worden, zostanie, zostaną, kommer";

pub(crate) const DONE_UNSPACED: &str =
    "成功, しました, されました, 完了, 되었습니다, 했습니다, 됐습니다, 완료, 已完成, 已发送, 已发布";
/// The same for a notice that ends with it: "Upload complete".
pub(crate) const ENDED: &str = "complete, completed, finished, successful, successfully, abgeschlossen, erfolgreich, terminé, terminée, réussi, réussie, completado, completada, completato, completata, concluído, concluída, voltooid, gelukt, zakończono, zakończone, tamamlandı, завершено, завершена, выполнено, اكتمل";
pub(crate) const WILL_UNSPACED: &str = "将, 將, 会, 會, 即将, ます, 합니다, 됩니다";
/// What saving is called. A question about that is no reason to ask.
pub(crate) const SAVING: &str = "save, resume, speichern, sichern, fortsetzen, enregistrer, reprendre, guardar, reanudar, salvar, retomar, salvare, riprendere, opslaan, hervatten, spara, gem, lagre, zapisać, kaydet, kaydedilsin, сохранить, حفظ";
pub(crate) const SAVING_UNSPACED: &str = "保存, 儲存, 저장";

/// Risky whatever they begin with, so these are looked for before what is harmless.
pub(crate) const STILL: &str = "don't save, do not save, dont save, don't keep, do not keep, discard, without saving, go to checkout, nicht speichern, nicht sichern, nicht behalten, ohne speichern, ohne zu speichern, \
    ne pas enregistrer, sans enregistrer, no guardar, sin guardar, não salvar, não guardar, sem salvar, non salvare, senza salvare, niet opslaan, niet bewaren, zonder opslaan, spara inte, utan att spara, gem ikke, ikke lagre, \
    nie zapisuj, bez zapisywania, kaydetme, kaydetmeden, не сохранять, без сохранения, neukládat";
pub(crate) const STILL_UNSPACED: &str =
    "不保存, 不存储, 不儲存, 保存しない, 保存せず, 저장 안 함, 저장 안함, 저장하지 않";

/// A name that begins with one of these only shows something, takes something back, or says what not to
/// do, as long as nothing is joined to it: "View sent mail", and not "View and send".
pub(crate) const FIRST: &str = "how do i, how can i, date de, date d, fecha de, datum van, view, show, sort, sort by, group by, filter, filter by, order by, arrange by, undo, find, search, see, browse, preview, go to, jump to, back to, return to, hide, \
    learn, how to, compare, expand, collapse, scroll to, copy, edit, manage, configure, customize, track, read, cancel sending, cancel upload, \
    zeige, zeigen, sortieren nach, gruppieren nach, filtern nach, suche, suchen, gehe zu, zurück zu, zurück zum, zurück zur, \
    afficher, voir, consulter, trier, classer par, grouper par, filtrer, rechercher, chercher, annuler la suppression, cómo, como, wie, hoe, jak, как, nasıl, annuler l envoi, annuler l'envoi, aller à, retour à, aperçu, imprimer, modifier, copier, masquer, gérer, \
    ver, mostrar, consultar, ordenar por, agrupar por, filtrar, buscar, deshacer, ir a, volver a, vista previa, imprimir, editar, copiar, ocultar, gestionar, \
    visualizar, exibir, classificar por, pesquisar, procurar, desfazer, ir para, voltar para, data de, data do, data da, gerenciar, \
    mostra, visualizza, vedi, ordina per, raggruppa per, filtra, cerca, annulla l eliminazione, annulla l'eliminazione, annulla l invio, annulla l'invio, annulla eliminazione, annulla invio, vai a, vai al, torna a, anteprima, stampa, data di, modifica, copia, nascondi, gestisci, \
    bekijk, toon, sorteren op, sorteer op, groeperen op, filteren op, zoeken, zoek, ga naar, terug naar, afdrukken, bewerken, verberg, beheer, \
    sortera efter, sök, ångra, gå till, tillbaka till, vis, sorter efter, søg, fortryd, angre, gå til, redigera, rediger, \
    pokaż, wyświetl, zobacz, sortuj, filtruj, szukaj, cofnij, przejdź do, wróć do, podgląd, edytuj, \
    показать, посмотреть, просмотреть, просмотр, сортировать, найти, поиск, отменить удаление, отменить отправку, перейти к, перейти в, вернуться к, изменить, показывать, \
    عرض, إظهار, فرز حسب, ترتيب حسب, بحث, تراجع عن, الانتقال إلى, הצג, מיין, חפש, देखें, खोजें";
pub(crate) const FIRST_UNSPACED: &str = "查看, 显示, 顯示, 檢視, 排序, 搜索, 搜尋, 撤销, 撤銷, 筛选, 篩選, 返回, 新建, 编辑, 編輯, 新規作成, ดู, แสดง, ค้นหา";
/// The same at the end of a name, where some languages have their verbs.
pub(crate) const LAST: &str = "löschen abbrechen, upload abbrechen, senden abbrechen, anzeigen, einblenden, ausblenden, ansehen, suchen, sortieren, filtern, drucken, bearbeiten, verwalten, rückgängig machen, \
    weergeven, bekijken, tonen, ongedaan maken, göster, görüntüle, geri al, düzenle, देखें";
pub(crate) const LAST_UNSPACED: &str = "排序, を表示, の表示, 検索, 並べ替え, 元に戻す, に戻る, を編集, しない, 済み, 順, を見る, 보기, 표시, 검색, 정렬, 실행 취소, 돌아가기, 편집, 안 함, 안함, 순";
/// What a name about a thing ends with: "Send settings". It says nothing of deleting: "Reset settings".
pub(crate) const THINGS: &str = "settings, date, method, methods, type, verlauf, übersicht, einstellungen, optionen, datum, instellingen, geçmişi, ayarları, listesi, tarihi";
pub(crate) const THINGS_UNSPACED: &str = "日期, 明细, 详情, 詳情, 方式, 时间, 時間, 履歴, 一覧, 詳細, 設定, 日時, 日付, 方法, 내역, 기록, 설정, 목록, 날짜, 방법";
/// Menus inside menus whose items only show something.
pub(crate) const PLACES: &str = "go, go to, sort, sort by, group by, arrange by, filter by, clean up by, show columns, gehe zu, sortieren nach, gruppieren nach, aller à, trier par, classer par, \
    ir a, ordenar por, agrupar por, ir para, classificar por, vai a, ordina per, raggruppa per, ga naar, sorteer op, sorteren op, sortera efter, gå till, sorter efter, gå til, \
    przejdź do, sortuj według, перейти, сортировка, сортировать по, 排序方式, 前往, 並べ替え, 表示順序, 정렬 기준";
/// Words that join one thing to do to another.
pub(crate) const JOINING: &str = "and, then, or, to buy, to pay, to send, und, dann, et, puis, y, e, luego, ed, poi, en, och, og, i, oraz, ve, и, затем, و";
pub(crate) const JOINING_UNSPACED: &str = "并, 並且, 和, 后, 後, して, 하고, 및, 한 후";

/// What the words of [`crate::words`] say with others around them. They are taken out before looking.
pub(crate) const HARMLESS: &str = "\
send to back, send backward, send backwards, bring forward, fast forward, skip forward, go forward, forward 10 seconds, forward 15 seconds, forward 30 seconds, step forward, \
sort order, tab order, reading order, stacking order, order by, in order, order details, order history, order number, order status, order total, \
sign in, sign out, sign up, sign language, dollar sign, plus sign, share price, market share, \
post code, post office, blog post, next post, previous post, view post, edit post, open post, new post, save post, \
release notes, release date, release year, press release, call history, call log, \
reset zoom, reset view, reset filters, reset filter, reset layout, reset columns, reset rotation, remove filter, remove filters, clear search, remove formatting, remove highlight, remove highlighting, remove bold, remove background color, remove focus, \
wire transfer details, transfer history, transfer speed, payment method, payment methods, payment history, pay period, pay stub, pay grade, \
report a view, view report, open report, run report, new report, print report, monthly report, weekly report, annual report, sales report, expense report, status report, report period, report title, report settings, report type, daily report, \
view request, new request, request details, request history, text wrap, block quote, blockquote, code block, new block, block style, text block, \
message all day, trade show, trade name, merge cells, merge and center, merge layers, push notifications, push up, push pin, tip of the day, show \
email address, email signature, view email, new email, open email, read email, previous email, next email, by email, email settings, work email, home email, \
renewal date, charge level, charge cycles, trust center, \
bid history, bidding rules, \
papierkorb öffnen, papierkorb anzeigen, ouvrir la corbeille, afficher la corbeille, abrir papelera, mostrar papelera, apri cestino, open prullenbak, \
partita firma, dove posta, posta in arrivo, posta inviata, \
del 1, del 2, \
purchase history, find and replace, search and replace, merge all windows, don't delete, do not delete, don't remove, don't send, nicht löschen, ne pas supprimer, no eliminar, no borrar, não excluir, non eliminare, niet verwijderen, ta inte bort, slet ikke, ikke slett, nie usuwaj, не удалять, \
    supprimer la mise en forme, effacer la mise en forme, effacer le filtre, effacer les filtres, formatierung löschen, filter löschen, filter entfernen, borrar formato, borrar filtros, quitar formato, quitar filtro, quitar filtros, limpar formatação, limpar filtros, remover filtro, remover filtros, cancella formattazione, rimuovi filtro, rimuovi filtri, opmaak wissen, filter wissen, filters wissen, ta bort formatering, wyczyść formatowanie, wyczyść filtry, biçimlendirmeyi temizle, filtreleri temizle, очистить формат, сбросить фильтр, сбросить фильтры, install guide, installation guide, date deleted, date sent, date published, purchase order, purchase orders, sales orders, work orders, standing orders, refund policy, return policy, cancellation policy, send receive, send receive settings, purchase date, push history, upload history, donation history, send options, share options, sharing options, install options, upgrade options, delivery options, payment options, shipping options, \
call settings, call waiting, call notes, tip jar, trust level, power of sale, subscribe to calendar feed, \
visa papperskorgen, visa historik, visa inköp, visa skickat";
/// The same for languages without spaces.
pub(crate) const HARMLESS_UNSPACED: &str = "已发送, 已删除, 已购买, 已付款, 已发布, 已安装, 已分享, 已订阅, 已提交, 已上传, 最近删除, 购买记录, 购买历史, 购买日期, 订阅内容, 付款记录, 付款方式, 支付方式, 支付记录, 转账记录, 申请记录, 退款记录, 充值记录, 预约记录, 报名记录, 运行记录, 删除记录, 购物车, 上传记录, 发送记录, 发布日期, 公开课, 分享记录, 提交记录, \
送信済み, 公開日, 支払方法, 支払い方法, 注文番号, 注文状況, 配信状況, 보낸 메일, 주문 번호, 결제 수단";

/// Buttons that say nothing by themselves; the window says what they agree to.
pub(crate) const VAGUE: &str = "ok, okay, yes, sì, confirm, accept, agree, i agree, allow, proceed, continue, done, finish, next, apply, go, complete, i understand, got it, submit, \
    ja, bestätigen, weiter, zustimmen, fertig, akzeptieren, erlauben, annehmen, abschließen, verstanden, oui, confirmer, accepter, continuer, valider, autoriser, terminer, suivant, j accepte, compris, \
    sí, si, sim, confirmar, aceptar, aceitar, continuar, permitir, finalizar, terminar, siguiente, seguinte, entendido, concluir, avançar, conferma, accetta, continua, consenti, procedi, fine, avanti, ho capito, \
    bevestigen, doorgaan, akkoord, toestaan, voltooien, volgende, begrepen, ga door, fortsätt, bekräfta, godkänn, klar, fortsæt, bekræft, fortsett, bekreft, ferdig, færdig, nästa, næste, neste, \
    tak, potwierdź, zgadzam się, dalej, kontynuuj, gotowe, zakończ, akceptuj, tamam, evet, onayla, devam, devam et, kabul et, bitir, ileri, да, ок, подтвердить, продолжить, разрешить, принять, готово, далее, завершить, согласен, \
    确定, 確定, 确认, 確認, 是, 好, 好的, 同意, 继续, 繼續, 允许, 允許, 完成, 下一步, はい, 続ける, 続行, 許可, 同意する, 確定する, 完了, 次へ, 了解, 확인, 예, 계속, 허용, 동의, 완료, 다음, نعم, موافق, تأكيد, متابعة, السماح, تم, التالي, כן, אישור, हाँ, ठीक है";
/// These only go on with what the window says, whatever comes after them: "Continue anyway".
pub(crate) const GOES_ON: &str = "ok, okay, sì, continue, proceed, go ahead, i understand, got it, do it, trotzdem fortfahren, fortfahren, continuer, continuar, procedi, prosegui, doorgaan, fortsätt, fortsæt, fortsett, kontynuuj, devam et, продолжить";
/// Saying no.
pub(crate) const NOS: &str = "no, no thanks, nein, non, no grazie, nee, nej, nei, nie, não, hayır, нет, لا, לא, 否, 不, いいえ, 아니요, 아니오";
/// With what they are about, these agree to something that is in none of the lists: "Confirm appointment".
pub(crate) const AGREES: &str = "valider, je valide, autoriser, accepter, valida, validar, autoriza, autorizza, akzeptieren, akzeptiere, accepteer, accepteren, acceptera, aksepter, akceptuj, zatwierdź, принять, принимаю, согласиться, согласовать, allow, approve, confirm, i confirm, yes, accept, agree to, bestätigen, bestätige, ja, confirmer, je confirme, oui, confirmar, confirmo, sí, sim, aceptar, aceitar, conferma, confermo, accetta, bevestig, bevestigen, \
    bekräfta, bekræft, bekreft, potwierdź, potwierdzam, tak, evet, подтвердить, подтверждаю, да, تأكيد, نعم, אישור";
pub(crate) const AGREES_LAST: &str = "bestätigen, annehmen, bevestigen, onayla, kabul et";
pub(crate) const AGREES_UNSPACED: &str = "确认, 確認, 确定, 確定, 同意, 接受";
pub(crate) const AGREES_LAST_UNSPACED: &str = "を確定, を確定する, を承認, に同意する, 확정, 확정하기";
/// These do nothing to what a window warns about.
pub(crate) const PLAIN: &str = "cancel, close, back, go back, no, not now, later, maybe later, remind me later, skip, save, save draft, save as, save as draft, keep editing, help, more, details, learn more, dismiss, open, reply, bold, italic, \
    abbrechen, schließen, zurück, nein, später, nicht jetzt, speichern, behalten, hilfe, mehr, annuler, fermer, retour, non, plus tard, enregistrer, conserver, aide, cancelar, cerrar, fechar, volver, voltar, atrás, más tarde, ahora no, agora não, mais tarde, guardar, salvar, ayuda, ajuda, \
    annulla, chiudi, indietro, no grazie, più tardi, non ora, salva, aiuto, annuleren, annuleer, sluiten, terug, nee, later, niet nu, bewaren, opslaan, avbryt, annuller, stäng, luk, lukk, tillbaka, tilbage, tilbake, nej, nei, senare, senere, spara, gem, lagre, \
    anuluj, zamknij, wstecz, nie, później, nie teraz, zapisz, pomoc, vazgeç, iptal, kapat, geri, hayır, sonra, şimdi değil, kaydet, yardım, отмена, отменить, закрыть, назад, нет, позже, не сейчас, сохранить, помощь, \
    取消, 关闭, 關閉, 返回, 否, 稍后, 稍後, 以后再说, 保存, 儲存, 帮助, キャンセル, 閉じる, 戻る, いいえ, 後で, あとで, ヘルプ, 취소, 닫기, 뒤로, 아니요, 나중에, 저장, 도움말, إلغاء, إغلاق, رجوع, لا, لاحقا, لاحقًا, حفظ, مساعدة, ביטול, סגור, रद्द करें";
/// Beginnings of names that keep things as they are, or save them.
pub(crate) const PLAIN_FIRST: &str = "cancel, don't, do not, keep, save, back, close, mute, behalten, garder, conserver, mantener, manter, mantieni, bewaar, behåll, behold, zachowaj, оставить";
/// A window that says a choice counts at once. Then an option nobody has listed may be a risky one.
pub(crate) const AT_ONCE: &str = "immediately, right away, instantly, as soon as you, automatically, sofort, umgehend, automatisch, immédiatement, aussitôt, tout de suite, automatiquement, inmediatamente, de inmediato, al instante, automáticamente, imediatamente, automaticamente, na hora, subito, immediatamente, direct, meteen, onmiddellijk, direkt, genast, omedelbart, straks, umiddelbart, natychmiast, od razu, hemen, anında, сразу, немедленно, мгновенно, فورا, فورًا, على الفور";
pub(crate) const AT_ONCE_UNSPACED: &str = "立即, 立刻, 马上, 即时生效, すぐに, 直ちに, 即座に, 즉시, 바로";
/// What a window says will happen.
pub(crate) const FUTURE: &str = "will, will be, wird, werden, sera, seront, será, serán, serão, sarà, saranno, verrà, verranno, wordt, worden, kommer, vil, zostanie, zostaną, będzie, edilecek, olacak, будет, будут, سيتم, سوف";
/// Menu items that type.
pub(crate) const PASTE: &str = "paste, autofill, einfügen, einsetzen, coller, pegar, colar, incolla, plakken, klistra in, indsæt, sæt ind, lim inn, wklej, yapıştır, вставить, لصق, הדבק, चिपकाएं";
pub(crate) const PASTE_UNSPACED: &str = "粘贴, 貼上, 貼り付け, ペースト, 붙여넣기, วาง";
/// Fields that look for something.
pub(crate) const SEARCH: &str = "search, find, filter, suche, suchen, durchsuchen, rechercher, recherche, buscar, pesquisar, procurar, cerca, zoeken, zoek, sök, søg, søk, szukaj, wyszukaj, ara, поиск, найти, بحث, חיפוש, खोजें";
/// A browser's own field for looking on the page. Its other one takes an address, or searches the web.
pub(crate) const ON_PAGE: &str = "find in page, find on page, find in this page, search in page, search this page, auf der seite suchen, auf seite suchen, in seite suchen, rechercher dans la page, buscar en la página, buscar en esta página, localizar na página, procurar na página, trova nella pagina, cerca nella pagina, zoeken op pagina, op pagina zoeken, sök på sidan, znajdź na stronie, sayfada bul, найти на странице";
pub(crate) const SEARCH_UNSPACED: &str = "搜索, 搜尋, 查找, 検索, 검색, ค้นหา";
