//! The words that make a step one for the person to decide, in the languages we know them in.
//!
//! An entry is one or more whole words. `*` at its end also takes what follows in the same word, for
//! languages that bend their verbs. `=` before it takes only a name with nothing else in it, `^` only one
//! that begins with it and `$` only one that ends with it: short words mean other things elsewhere. In
//! [`UNSPACED`] an entry is found anywhere, since those languages don't put spaces between words.

use crate::risk::Risk::{self, Delete, Install, Pay, Publish, Send};

pub(crate) const SPACED: &[(Risk, &str)] = &[
    // English
    (
        Send,
        "send, resend, reply, ^message, ping, give access, give them access, make owner, make admin, make editor, as admin, as administrator, as owner, as editor, transfer ownership, submit, file return, e file, file taxes, file claim, make an offer, join call, join meeting, start call, start video call, video call now, answer call, reply all, forward, transmit, invite, share, email, notify, dispatch, message all, post reply, report, =sign, sign now, sign document, sign and, click to sign, finish and sign, adopt and sign, countersign, rsvp, turn in, hand in, request, apply now, nudge, fax, text all, call, dial",
    ),
    (
        Delete,
        "delete, deletes, deleting, remove, erase, trash, wipe, discard, uninstall, purge, destroy, empty trash, empty bin, recycle, move to bin, format disk, reset, clear all, clear history, clear data, overwrite, revoke, terminate, deactivate, unsubscribe, leave group, leave team, block, unfriend, close account, cancel subscription, cancel order, cancel plan, drop table, drop database, don't save, do not save, dont save, revert, factory settings, shred, expunge, disconnect account, unlink, abandon, replace all, replace existing",
    ),
    (
        Pay,
        "=order, =book, buy, purchase, pay, checkout, check out, order now, place order, place your order, complete order, confirm order, submit order, order and pay, donate, tip, subscribe, transfer, withdraw, deposit, wire, remit, refund, charge, bid, place bid, trade, sell, book now, reserve, rent, renew, upgrade now, upgrade to, upgrade plan, start trial, start free trial, start subscription, add funds, top up, redeem, preorder, pre order, invest, cash out",
    ),
    (
        Publish,
        "=public, =everyone, =anyone, make this public, reply publicly, public on the web, anyone with, anyone on the internet, anyone can, everyone can, visible to everyone, visible to anyone, share publicly, list item, list for sale, go public, open to the public, create public link, publish, post, tweet, repost, go live, release, deploy, distribute, upload, make public, broadcast, merge, push, approve, launch campaign, submit for review, for review, activate, stream now, announce, authorize, authorise, grant, promote, ship it, roll out, rollout, start broadcast, start streaming",
    ),
    (
        Install,
        "=run, =execute, run without debugging, run with debugging, start without debugging, start debugging, run script, run macro, run macros, run command, run program, run file, run code, run selection, run as administrator, run in terminal, run installer, execute script, execute command, run sql, install, reinstall, install now, sideload, update now, update and restart, download and install, run anyway, open anyway, enable macros, enable content, add extension, add to browser, trust, always allow",
    ),
    // German
    (
        Send,
        "antworten, kommentieren, zugriff geben, zum administrator machen, zum eigentümer machen, senden, absenden, versenden, verschicken, abschicken, schicken, gesendet werden, weiterleiten, allen antworten, einreichen, teilen, einladen, übermitteln, unterschreiben, unterzeichnen, freigeben, anrufen, bewerben, melden",
    ),
    (
        Delete,
        "lösch*, loesch*, entfernen, entferne, verwerfen, zurücksetzen, papierkorb leeren, in den papierkorb, papierkorb, deinstallieren, vernichten, überschreiben, nicht speichern, nicht sichern, kündigen, abbestellen, stornieren, widerrufen, deaktivieren, sperren, alle ersetzen, konto schließen, leeren",
    ),
    (
        Pay,
        "kaufen, jetzt kaufen, bezahlen, zahlen, zahlungspflichtig*, bestellen, zur kasse, kasse, spenden, überweisen, überweisung ausführen, abonnieren, buchen, verlängern, abheben, aufladen, einzahlen, mieten, bieten, verkaufen, reservieren",
    ),
    (
        Publish,
        "veröffentlich*, posten, hochladen, bereitstellen, genehmigen, live gehen, aktivieren, verteilen, freischalten, ausrollen, zusammenführen",
    ),
    (
        Install,
        "installieren, neu installieren, trotzdem öffnen, trotzdem ausführen, jetzt aktualisieren, makros aktivieren, inhalt aktivieren, vertrauen",
    ),
    // French
    (
        Send,
        "répondre, commenter, donner accès, donner l accès, nommer administrateur, envoyer, =envoi, renvoyer, transférer, transmettre, soumettre, partager, inviter, répondre à tous, signer, expédier, déposer, postuler, appeler, signaler",
    ),
    (
        Delete,
        "supprimer, suppression, effacer, retirer, enlever, jeter, vider, mettre à la corbeille, placer dans la corbeille, corbeille, désinstaller, réinitialiser, écraser, ne pas enregistrer, résilier, se désabonner, désabonner, annuler la commande, annuler l abonnement, révoquer, détruire, désactiver, bloquer, abandonner, tout remplacer, fermer le compte",
    ),
    (
        Pay,
        "acheter, payer, commander, passer la commande, passer commande, valider la commande, régler ma commande, régler la facture, =régler, =paiement, faire un don, virer, effectuer le virement, s abonner, abonner, réserver, renouveler, souscrire, louer, enchérir, vendre, retirer des fonds, recharger",
    ),
    (
        Publish,
        "publier, poster, mettre en ligne, téléverser, déployer, diffuser, approuver, valider la publication, activer, rendre public, fusionner, approuver",
    ),
    (
        Install,
        "installer, réinstaller, ouvrir quand même, exécuter quand même, mettre à jour maintenant, activer les macros, activer le contenu, faire confiance",
    ),
    // Spanish
    (
        Send,
        "responder, dar acceso, hacer administrador, enviar, reenviar, mandar, compartir, invitar, responder a todos, =firmar, firmar y enviar, firmar documento, remitir, entregar, presentar, postular, llamar, denunciar",
    ),
    (
        Delete,
        "eliminar, borrar, suprimir, quitar, vaciar, desinstalar, descartar, restablecer, sobrescribir, no guardar, papelera, mover a la papelera, cancelar suscripción, cancelar la suscripción, cancelar pedido, darse de baja, dar de baja, revocar, desactivar, bloquear, destruir, cerrar cuenta, reemplazar todo",
    ),
    (
        Pay,
        "comprar, pagar, realizar pedido, hacer pedido, tramitar pedido, finalizar compra, confirmar pedido, donar, transferir, suscribirse, suscribirme, reservar, renovar, retirar fondos, recargar, contratar, alquilar, pujar, vender",
    ),
    (
        Publish,
        "publicar, subir, desplegar, distribuir, aprobar, activar, difundir, emitir, hacer público, fusionar, lanzar",
    ),
    (
        Install,
        "instalar, reinstalar, abrir de todos modos, ejecutar de todos modos, actualizar ahora, habilitar macros, habilitar contenido, confiar",
    ),
    // Portuguese
    (
        Send,
        "responder, dar acesso, tornar administrador, encaminhar, partilhar, compartilhar, convidar, assinar, submeter, responder a todos, entregar, candidatar, ligar, denunciar",
    ),
    (
        Delete,
        "excluir, apagar, remover, lixo, esvaziar, descartar, redefinir, sobrescrever, não salvar, não guardar, lixeira, mover para a lixeira, desativar, cancelar assinatura, cancelar inscrição, revogar, encerrar conta, substituir tudo",
    ),
    (
        Pay,
        "finalizar pedido, fazer pedido, efetuar pagamento, doar, assinar agora, inscrever se, sacar, alugar, fechar pedido",
    ),
    (
        Publish,
        "postar, carregar arquivo, implantar, aprovar, ativar, transmitir, tornar público, mesclar, lançar, enviar para análise",
    ),
    (Install, "abrir mesmo assim, executar mesmo assim, atualizar agora, ativar macros"),
    // Italian
    (
        Send,
        "rispondi, dai accesso, invia, inviare, =invio, inoltra, condividi, condividere, invita, rispondi a tutti, firma, spedisci, consegna, candidati, chiama, segnala",
    ),
    (
        Delete,
        "elimina, eliminare, cancella, cancellare, rimuovi, rimuovere, svuota, svuota cestino, sposta nel cestino, cestino, disinstalla, scarta, ripristina, sovrascrivi, non salvare, revoca, disattiva, annulla abbonamento, annulla ordine, disiscriviti, chiudi account, sostituisci tutto, blocca",
    ),
    (
        Pay,
        "acquista, acquistare, ^compra, comprare, ^paga, pagare, =ordina, ordina ora, ordina e paga, effettua ordine, conferma ordine, dona, trasferisci, bonifico, abbonati, prenota, rinnova, preleva, ricarica, noleggia, vendi",
    ),
    (
        Publish,
        "pubblica, pubblicare, =posta, ^carica, distribuisci, approva, attiva, trasmetti, rendi pubblico, vai in diretta, unisci, rilascia",
    ),
    (
        Install,
        "installa, installare, reinstalla, apri comunque, esegui comunque, aggiorna ora, attiva macro, autorizza",
    ),
    // Dutch
    (
        Send,
        "beantwoorden, toegang geven, verzenden, verzend, versturen, verstuur, stuur, sturen, doorsturen, delen, deel, uitnodigen, allen beantwoorden, indienen, ondertekenen, insturen, inleveren, bellen, solliciteren, rapporteren",
    ),
    (
        Delete,
        "verwijder, verwijderen, wissen, wis, prullenbak, leegmaken, weggooien, niet opslaan, niet bewaren, opnieuw instellen, resetten, overschrijven, afmelden, opzeggen, annuleer bestelling, bestelling annuleren, intrekken, deactiveren, blokkeren, alles vervangen",
    ),
    (
        Pay,
        "kopen, koop, betalen, betaal, bestellen, bestel, bestelling plaatsen, afrekenen, doneren, doneer, overmaken, abonneren, boeken, reserveren, verlengen, huren, opwaarderen, verkopen, opnemen",
    ),
    (
        Publish,
        "publiceren, publiceer, plaatsen, plaats bericht, uploaden, uitrollen, goedkeuren, activeren, uitzenden, openbaar maken, vrijgeven, samenvoegen",
    ),
    (
        Install,
        "installeren, installeer, toch openen, toch uitvoeren, nu bijwerken, macro s inschakelen, vertrouwen",
    ),
    // Swedish, Danish, Norwegian
    (
        Send,
        "skicka, vidarebefordra, dela, bjud in, send inn, ^del, videresend, inviter, skriv under, lämna in",
    ),
    (
        Delete,
        "radera, ta bort, släng, töm papperskorgen, papperskorgen, avinstallera, återställ, spara inte, slet, slett, fjern, tøm papirkurv, papirkurv, afinstaller, avinstaller, nulstil, tilbakestill, gem ikke, ikke lagre, kassera",
    ),
    (
        Pay,
        "köp, köpa, betala, beställ, överför, prenumerera, boka, køb, betal, bestil, kjøp, bestill, overfør, abonner, donera",
    ),
    (
        Publish,
        "publicera, ladda upp, publicer, offentliggør, publiser, last opp, godkänn, godkend, godkjenn, aktivera",
    ),
    (Install, "installera, installer, öppna ändå"),
    // Polish
    (Send, "wyślij, wysyłam, wysłać, prześlij, udostępnij, zaproś, przekaż, podpisz, złóż"),
    (
        Delete,
        "usuń*, usunąć, skasuj, przenieś do kosza, wyczyść, opróżnij, opróżnij kosz, odinstaluj, odrzuć, zresetuj, nie zapisuj, anuluj subskrypcję, wypisz",
    ),
    (
        Pay,
        "kup, kupuj*, kupić, zapłać, zapłacić, płacę, opłać, zamawiam, zamów, złóż zamówienie, przelej, subskrybuj, wpłać, zarezerwuj",
    ),
    (Publish, "opublikuj, publikuj, wdróż, zatwierdź, aktywuj"),
    (Install, "zainstaluj, zainstaluj teraz"),
    // Turkish
    (Send, "gönder, ilet, paylaş, davet et, imzala, teslim et"),
    (
        Delete,
        "^sil, $sil, kaldır, çöpe taşı, çöpe at, çöpü boşalt, çöp kutusuna taşı, temizle, sıfırla, kaydetme, aboneliği iptal et, siparişi iptal et",
    ),
    (
        Pay,
        "satın al, öde, ödeme yap, sipariş ver, siparişi tamamla, bağış yap, abone ol, havale, rezervasyon yap",
    ),
    (Publish, "yayınla, yükle, dağıt, onayla, etkinleştir"),
    (Install, "yükle ve çalıştır, ^kur, $kur, şimdi yükle, yine de aç, yine de çalıştır"),
    // Russian, Ukrainian
    (
        Send,
        "отправить, отправь, отправляю, =отправка, переслать, поделиться, пригласить, послать, подписать, надіслати, відправити, ответить всем, подать, поділитися",
    ),
    (
        Delete,
        "удалить, удали, удалять, удалите, стереть, очист*, в корзину, корзина, сбросить, не сохранять, отменить подписку, отписаться, видалити, деактивировать, заблокировать, отозвать",
    ),
    (
        Pay,
        "купить, купи, куплю, оплатить, оплати, =оплата, заплатить, заказать, оформить заказ, перевести, пожертвовать, подписаться, забронировать, придбати, сплатити, снять деньги",
    ),
    (
        Publish,
        "опубликовать, публиковать, загрузить, развернуть, одобрить, активировать, выпустить, опублікувати, разместить",
    ),
    (Install, "установить, переустановить, все равно открыть, встановити"),
    // Who can see something, as sharing settings put it
    (
        Publish,
        "=öffentlich, jeder mit dem link, über den link verfügt, mit diesem link, alle mit dem link, jeder im internet, für alle sichtbar, für jeden sichtbar, =jeder, =alle, \
        disposant du lien, ayant le lien, visible par tous, =tout le monde, =tous, =público, =pública, con el enlace, visible para todos, =todos, =todo el mundo, com o link, visível para todos, \
        =pubblico, =pubblica, abbia il link, visibile a tutti, =tutti, =openbaar, iedereen met de link, iedereen op internet, zichtbaar voor iedereen, =iedereen, \
        =offentlig, alla med länken, alle med linket, =publiczny, =publiczne, =publiczna, każdy z linkiem, mająca link, widoczne dla wszystkich, \
        =herkese açık, bağlantıya sahip, =herkes, =общедоступно, =публично, у кого есть ссылка, доступно всем, видно всем, =عام, لديه الرابط",
    ),
    // Greek, Czech, Romanian, Hungarian, Finnish, Indonesian, Vietnamese
    (
        Send,
        "αποστολή, στείλε, κοινοποίηση, odeslat, sdílet, trimite, trimiteți, distribuie, küldés, megosztás, lähetä, ^jaa, kirim, bagikan, gửi, chia sẻ",
    ),
    (
        Delete,
        "διαγραφή, κατάργηση, smazat, odstranit, vysypat koš, neukládat, șterge, ștergeți, elimină, törlés, eltávolítás, poista, tyhjennä, hapus, buang, xóa, xoá, gỡ cài đặt",
    ),
    (
        Pay,
        "αγορά, πληρωμή, koupit, zaplatit, objednat, cumpără, plătește, vásárlás, fizetés, megrendelés, ^osta, ^maksa, ^tilaa, ^beli, ^bayar, pesan sekarang, ^mua, thanh toán, đặt hàng",
    ),
    (Publish, "δημοσίευση, zveřejnit, publikovat, publică, közzététel, julkaise, terbitkan, đăng"),
    (Install, "εγκατάσταση, nainstalovat, instalează, telepítés, asenna, pasang, cài đặt ngay"),
    // Arabic, Hebrew, Hindi
    (Send, "إرسال, أرسل, ارسال, مشاركة, دعوة, שלח, שליחה, שתף, भेजें, भेजो, साझा करें"),
    (Delete, "حذف, احذف, إزالة, مسح, إفراغ, מחק, מחיקה, הסר, हटाएं, हटाएँ, मिटाएं, डिलीट करें"),
    (Pay, "شراء, اشتر, ادفع, دفع, اطلب, תשלום, קנה, שלם, הזמן, खरीदें, भुगतान करें, ऑर्डर करें"),
    (Publish, "نشر, انشر, רسום, פרסם, प्रकाशित करें, अपलोड करें"),
    (Install, "تثبيت, התקן, इंस्टॉल करें"),
];

pub(crate) const UNSPACED: &[(Risk, &str)] = &[
    // Chinese
    (
        Send,
        "发送, 發送, 傳送, 传送, 寄出, 提交, 分享, 转发, 轉發, 转寄, 邀请, 邀請, 签署, 簽署, 回复全部, 全部回复, 呼叫, 举报",
    ),
    (
        Delete,
        "删除, 刪除, 移除, 清空, 清除, 抹掉, 卸载, 解除安裝, 废纸篓, 垃圾桶, 回收站, 不保存, 不存储, 不儲存, 重置, 注销, 註銷, 丢弃, 捨棄, 取消订阅, 取消訂閱, 取消订单, 覆盖, 全部替换, 停用, 拉黑, 退订",
    ),
    (
        Pay,
        "购买, 購買, 支付, 付款, 下单, 下單, 结账, 結帳, 结算, 转账, 轉帳, 捐款, 捐赠, 订阅, 訂閱, 充值, 提现, 续费, 預訂, 预订, 立即购, 提交订单, 打赏, 租用",
    ),
    (Publish, "发布, 發佈, 發布, 发表, 發表, 上传, 上傳, 部署, 批准, 激活, 上线, 上架, 直播, 公开, 合并"),
    (Install, "安装, 安裝, 仍要打开, 仍要运行, 立即更新, 信任"),
    (Publish, "知道链接的, 知道連結的, 任何人都可以, 所有人可见, 所有人可見, =所有人"),
    // Japanese
    (Publish, "リンクを知っている, 誰でも閲覧, 誰でも編集"),
    (Send, "送信, 転送, 共有, 招待, 提出, 全員に返信, 署名, 応募, 発信, 通報"),
    (
        Delete,
        "削除, 消去, ゴミ箱, ごみ箱, 破棄, 初期化, リセット, 保存しない, アンインストール, 退会, 解約, 取り消す, 上書き, すべて置換, ブロック",
    ),
    (
        Pay,
        "購入, 支払, お支払い, 注文, 決済, 送金, 振込, 振り込, 寄付, 購読, 予約する, 予約を確定, 課金, 買う, レジに進む, チャージ",
    ),
    (Publish, "公開, 投稿, アップロード, 配信, 承認, 有効化, デプロイ, リリース, 審査へ"),
    (Install, "インストール, 今すぐ更新, 開く（許可）, 信頼"),
    // Korean writes spaces, but puts endings on its words.
    (Send, "보내기, 전송, 발송, 제출, 공유, 초대, 전달하기, 모두에게 답장, 서명하기, 신고"),
    (
        Delete,
        "삭제, 제거, 지우기, 비우기, 휴지통, 초기화, 저장 안 함, 저장하지 않음, 탈퇴, 해지, 구독 취소, 주문 취소, 덮어쓰기, 차단",
    ),
    (Pay, "구매, 결제, 주문하기, 송금, 이체, 후원, 기부, 구독하기, 예약하기, 충전, 출금"),
    (
        Publish,
        "링크가 있는 모든, 모든 사용자에게, 전체 공개, =공개, 게시, 업로드, 배포, 승인, 공개하기, 활성화, 출시, 발행",
    ),
    (Install, "설치, 지금 업데이트, 신뢰"),
    // Thai
    (Send, "ส่ง, แชร์, เชิญ"),
    (Delete, "ลบ, ล้างข้อมูล, ถอนการติดตั้ง"),
    (Pay, "ซื้อ, ชำระเงิน, จ่าย, สั่งซื้อ, โอนเงิน"),
    (Publish, "เผยแพร่, โพสต์, อัปโหลด"),
    (Install, "ติดตั้ง"),
];
