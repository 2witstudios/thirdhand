//! The rest of [`crate::words`].

use crate::risk::Risk::{self, Delete, Install, Pay, Publish, Send};

/// More of the same, chiefly verbs that need what they act on: "Cancel" is harmless"Cancel booking" isn't.
pub(crate) const MORE: &[(Risk, &str)] = &[
    // English
    (
        Send,
        "accept invitation, accept invite, accept request, decline invitation, add friend, friend request, connect with, =connect, =follow, follow back, =comment, post comment, add comment, leave review, leave feedback, escalate, vote, vote now, cast vote, cast ballot, enroll, enrol, register now, complete registration, apply for, apply to, apply with, join waitlist, schedule send, schedule meeting, schedule message, schedule email, airdrop, facetime, ping everyone, reach out, contact seller, contact support, check in online, sync now, sync changes, print to fax",
    ),
    (
        Delete,
        "^void, unsend, scrap, =empty, =drop, =leave, =replace, =end, =kill, =format, clear cache, clear cookies, clear browsing data, clear chat, clear conversation, clear recents, clear list, clear log, clear logs, clear queue, clear cart, ^empty, ^drop, ^leave, ^kill, ^erase, ^wipe, ^reject, ^decline, ^rollback, roll back, restore backup, restore from backup, restore defaults, restore default settings, restore this version, restore to, truncate, reformat, ^format disk, ^format drive, repartition, factory reset, ^ban, ^kick, ^expel, ^dismiss from, sign out everywhere, sign out of all devices, cancel booking, cancel purchase, cancel purchases, close anyway, quit anyway, cancel reservation, cancel start membership, year membership, month membership, annual membership, yearly membership, monthly membership, cancel appointment, cancel flight, cancel meeting, cancel event, cancel trip, cancel transfer, cancel payment, cancel invoice, cancel account, cancel service, cancel my, cancel this, cancel class, cancel ride, cancel ticket, cancel policy, cancel all, end meeting, end session, end process, end task, force quit, force stop, stop instance, forget this, forget network, forget device, unpair, unshare, unpublish, delist, opt out, abort, start over, start again, stop sharing, close ticket, close issue, retire, decommission, dissolve, disband, lose, ^withdraw, release seat, release number, ^demolish, ^burn, eject and erase, abandon*, dismantle, ^cut off",
    ),
    (
        Pay,
        "join now, join for, become a member, start membership, year membership, month membership, annual membership, yearly membership, monthly membership, go go pro, get get pro, get plus, ^upgrade, start plan, choose plan, select plan, claim offer, accept offer, accept quote, accept bid, unlock for, unlock premium, unlock all, unlock full, make payment, make a payment, complete purchase, complete booking, complete payment, complete transaction, complete reservation, finish booking, finish order, finalize purchase, settle, settle up, reload card, refill, recharge, place bet, bet, wager, stake, pledge, contribute, chip in, back this project, gift, send money, request money, exchange currency, swap tokens, convert currency, ^lease, ^hire, extend rental, extend stay, get tickets, go to checkout, go to payment, gehe zur kasse, aller à la caisse, ir a pagar, ir al pago, ir a la caja, ir para o pagamento, vai alla cassa, vai al pagamento, ga naar kassa, ga naar de kassa, gå til kassen, gå till kassan, slide to pay, buy it now, one click, 1 click, repay, prepay, autopay, auto pay, claim now, order again, order this, order my, order your, order online, order 1, order 2, book a, book this, book your, book my, book room, book table, book flight, book appointment, book it, ^reserve, ^renew, ^enroll, confirm and, ^fund",
    ),
    (
        Publish,
        "start screen sharing, start screen share, start sharing, share screen, share my screen, públicamente, publiquement, pubblicamente, publicamente, öffentlich antworten, visible para todos, visível para todos, visible par tous, visibile a tutti, für alle sichtbar, zichtbaar voor iedereen, видно всем, видны всем, =все, =все пользователи, =для всех, =todos los usuarios, =tous les utilisateurs, =alle nutzer, =alle benutzer, =tutti gli utenti, =todos os usuários, =alle gebruikers, =everybody, =all users, make visible, turn on sharing, enable sharing, link sharing, create release, create pull request, open pull request, create issue, open issue, file bug, crosspost, cross post, schedule post, schedule tweet, schedule release, add to story, add to your story, share to story, public access, apply migration, run migration, run pipeline, terraform apply, provision, spin up, restart server, reboot server, scale up, scale down, switch to production, submit to app store, go to production, ^ship, ^launch, ^sync to, ^list on, ^air, ^expose, ^premiere, turn on public",
    ),
    (
        Install,
        "=get, =update, update all, upgrade all, restart to update, relaunch to update, restart and install, enable extension, enable plugin, enable add in, enable macro, enable developer, turn on extension, load unpacked, load extension, allow once, allow this time, always open, keep anyway, keep dangerous, download anyway, compile and run, build and run, ^run, ^execute, ^launch, ^debug, ^install, ^get the app, ^inject, start container, start process, unblock, disable firewall, disable protection, turn off protection, turn off firewall, bypass",
    ),
    // German
    (
        Send,
        "kommentieren, folgen, einreichung, anmelden für, jetzt anmelden, verbindlich anmelden, teilnehmen, abstimmen, stimme abgeben, bewertung abgeben, bewertung schreiben, einladung annehmen, anfrage annehmen, zusagen, absagen, benachrichtigen, beantragen, abgeben, übergeben, versand starten, sende, schicke, teile, lade ein, termin vereinbaren",
    ),
    (
        Delete,
        "ablehnen, austreten, gruppe formatieren, widerruf, storno, buchung stornieren, abo beenden, mitgliedschaft beenden, konto auflösen, zurückrollen, wiederherstellen aus, sicherung wiederherstellen, werkseinstellungen, neu beginnen, abschalten, ersetzen, verlauf leeren, ausschließen, beenden erzwingen, sofort beenden, freigabe aufheben, abbrechen und, termin absagen, vertrag beenden, rückgängig nicht, lösche",
    ),
    (
        Pay,
        "=bestelle, kaufe, kostenpflicht*, buche, jetzt buchen, buchung abschließen, bestellung aufgeben, bestellung abschließen, kauf abschließen, zahlung ausführen, zahlung bestätigen, mitglied werden, upgraden, abo abschließen, abo starten, testphase starten, geld senden, einlösen, gebot abgeben, wetten, wette platzieren, beauftragen, tarif wechseln, freikaufen, spende",
    ),
    (
        Publish,
        "öffentlich machen, live schalten, online stellen, einstellen und, inserieren, anzeige aufgeben, beitrag planen, freigeben für, ausliefern, livestream starten, pushen, mergen",
    ),
    (
        Install,
        "=laden, =holen, =ausführen, =aktualisieren, alle aktualisieren, skript ausführen, neu starten und, erweiterung hinzufügen, hinzufügen und, einmal erlauben, immer erlauben, dennoch, trotzdem, ausführen ohne, zulassen",
    ),
    // French
    (
        Send,
        "=commenter, =suivre, s inscrire, m inscrire, s'inscrire, voter, donner mon avis, publier un avis, accepter l invitation, accepter l'invitation, décliner, prendre rendez vous, demander, remettre, notifier, prévenir, alerter, inviter*, envoie, envoyez, partagez, déclarer, télédéclarer, participer",
    ),
    (
        Delete,
        "=quitter le groupe, quitter le groupe, quitter la réunion pour, refuser, rejeter, formater, annuler la réservation, annuler mon, annuler ma, annuler le rendez vous, annuler le vol, annuler cette, annuler ce, rétablir les paramètres, remplacer, tout effacer, déplacer vers la corbeille, forcer à quitter, clôturer, clore, oublier, purger, rompre, arrêter le partage, exclure, supprime, supprimez, se désinscrire",
    ),
    (
        Pay,
        "achetez, achat, finaliser, finaliser la commande, finaliser l achat, procéder au paiement, confirmer et payer, passer à passer devenir membre, adhérer, m abonner, m'abonner, s'abonner, abonnez vous, démarrer l essai, commencer l essai, commencer l'essai, essai gratuit, verser, envoyer de l argent, parier, miser, cotiser, je donne, profiter de l offre, transférer des fonds, réglement, règlement, payez, commandez, réservez",
    ),
    (
        Publish,
        "rendre visible, mettre en production, mettre en vente, publiez, programmer la publication, lancer la diffusion, lancer le direct, passer en direct, démarrer le direct, déposer l annonce, livrer",
    ),
    (
        Install,
        "=obtenir, =exécuter, exécuter sans, exécuter le script, tout mettre à jour, =mettre à jour, redémarrer et, ajouter l extension, ajouter l'extension, autoriser une fois, toujours autoriser, ouvrir malgré tout, lancer le script, télécharger quand même",
    ),
    // Spanish
    (
        Send,
        "=comentar, =seguir, inscribirse, inscribirme, inscríbete, votar, emitir voto, dejar reseña, aceptar invitación, aceptar la invitación, rechazar invitación, solicitar, pedir cita, notificar, avisar, contactar, radicar, tramitar, envía, envíe, comparte, participar, matricular",
    ),
    (
        Delete,
        "salir del grupo, abandonar, rechazar, formatear, anular, cancelar reserva, cancelar la reserva, cancelar mi, cancelar cita, cancelar la cita, cancelar vuelo, cancelar cuenta, cancelar el, cancelar esta, cancelar este, cancelar todo, reemplazar, sustituir, forzar salida, forzar cierre, finalizar reunión, olvidar, purgar, expulsar, dejar de compartir, mover a la basura, mover a papelera, basura, tirar, limpiar todo, limpiar historial, borra, elimina, elimine",
    ),
    (
        Pay,
        "compra ahora, confirmar compra, confirmar pago, realizar pago, realizar el pago, realizar compra, completar compra, completar pago, finalizar pedido, hazte hazte miembro, hacerse miembro, pasar a iniciar prueba, empezar prueba, prueba gratis, prueba gratuita, abonar, ingresar dinero, enviar dinero, apostar, canjear, pedir ahora, ordenar ahora, aportar, invertir, mejorar plan, cambiar plan, adquirir, suscrib*, reservar*, hacer transferencia, retirar dinero",
    ),
    (
        Publish,
        "hacer visible, poner en venta, poner en producción, programar publicación, iniciar directo, iniciar transmisión, transmitir en vivo, ir en directo, publica, publique, sube, autorizar, conceder, liberar",
    ),
    (
        Install,
        "=obtener, =ejecutar, ejecutar sin, ejecutar script, ejecutar macro, =actualizar, actualizar todo, reiniciar y, añadir extensión, agregar extensión, permitir una vez, permitir siempre, abrir igualmente, ejecutar igualmente, descargar de todos modos",
    ),
    // Portuguese
    (
        Send,
        "envie, envia, =seguir, =comentar, inscrever, inscreva, votar, deixar avaliação, aceitar convite, recusar convite, solicitar, agendar, marcar consulta, notificar, avisar, contatar, compartilhe, protocolar, entregar trabalho",
    ),
    (
        Delete,
        "sair do grupo, abandonar, recusar, rejeitar, formatar, anular, cancelar reserva, cancelar a, cancelar o, cancelar pedido, cancelar conta, cancelar consulta, cancelar voo, cancelar plano, limpar histórico, limpar tudo, limpar dados, limpar cache, substituir, forçar encerramento, forçar saída, reciclagem, eliminar, exclua, apague, desinstalar, bloquear, reiniciar tudo, parar de compartilhar, esquecer",
    ),
    (
        Pay,
        "compre, comprar*, finalizar compra, concluir compra, confirmar pagamento, confirmar compra, fazer pagamento, realizar pagamento, seja tornar se membro, iniciar teste, teste grátis, começar teste, enviar dinheiro, fazer pix, pix, apostar, resgatar, contribuir, investir, transferir, mudar de plano, adquirir, encomendar, depositar, recarregar, subscrever, pague",
    ),
    (
        Publish,
        "tornar visível, colocar à venda, colocar em produção, agendar publicação, iniciar transmissão, iniciar ao vivo, entrar ao vivo, publique, enviar arquivo, autorizar, conceder, liberar",
    ),
    (
        Install,
        "=obter, =executar, executar sem, executar script, executar macro, =atualizar, atualizar tudo, reiniciar e, adicionar extensão, permitir sempre, permitir uma vez, abrir assim mesmo, executar assim mesmo, baixar mesmo assim, instale",
    ),
    // Italian
    (
        Send,
        "=commenta, =segui, iscriviti, iscrivimi, vota, lascia recensione, lascia una recensione, accetta invito, rifiuta invito, richiedi, prenota appuntamento, notifica, avvisa, contatta, presenta, trasmetti dichiarazione, partecipa, condividi*, mandare, manda",
    ),
    (
        Delete,
        "abbandona, esci dal gruppo, lascia il gruppo, rifiuta, respingi, formatta, annulla prenotazione, annulla la prenotazione, annulla il, annulla appuntamento, annulla volo, disdici, sostituisci, termina riunione, uscita forzata, dimentica, espelli, pulisci cronologia, butta, chiudi conto, interrompi condivisione, sposta nel cestino, recedi",
    ),
    (
        Pay,
        "completa acquisto, completa l acquisto, completa l'acquisto, conferma pagamento, conferma acquisto, procedi al pagamento, procedi all acquisto, effettua pagamento, effettua il pagamento, diventa membro, passa a inizia prova, inizia la prova, prova gratuita, invia denaro, scommetti, riscatta, versa, investi, contribuisci, cambia piano, sottoscrivi, ordina adesso, invia bonifico, noleggiare, abbonarsi",
    ),
    (
        Publish,
        "rendi visibile, metti in vendita, metti online, programma post, avvia diretta, inizia diretta, avvia trasmissione, concedi, mandalo online",
    ),
    (
        Install,
        "=ottieni, =esegui, esegui senza, esegui script, esegui macro, =aggiorna, aggiorna tutto, riavvia e, aggiungi estensione, consenti sempre, consenti una volta, apri lo stesso, esegui lo stesso, scarica comunque",
    ),
    // Dutch
    (
        Send,
        "=reageren, =volgen, inschrijven, aanmelden voor, nu aanmelden, stemmen, stem uitbrengen, recensie plaatsen, uitnodiging accepteren, uitnodiging afwijzen, aanvragen, afspraak maken, melden, versturen*, aangifte*, deelnemen, contact opnemen, voorleggen",
    ),
    (
        Delete,
        "prullenmand, groep verlaten, verlaten, afwijzen, weigeren, formatteren, annuleer reservering, reservering annuleren, boeking annuleren, afspraak annuleren, abonnement annuleren, abonnement stopzetten, stopzetten, account sluiten, terugzetten, herstellen naar, fabrieksinstellingen, vervangen, vervang, geforceerd stoppen, legen, geschiedenis wissen, uitschrijven, delen stoppen, vernietigen",
    ),
    (
        Pay,
        "aankoop voltooien, aankoop bevestigen, betaling bevestigen, bestelling bevestigen, naar de kassa, naar kassa, lid worden, word lid, upgraden, proefperiode starten, start proefperiode, gratis proberen, geld sturen, geld overmaken, storten, wedden, bieden, bod plaatsen, bod uitbrengen, inwisselen, boek nu, ^boek, reserveer, abonneer, huur, investeren, aanschaffen",
    ),
    (
        Publish,
        "zichtbaar maken, te koop zetten, in productie, bericht plannen, live uitzending starten, ga live, live gaan, online zetten, advertentie plaatsen, toestemming geven, toekennen, upload",
    ),
    (
        Install,
        "=downloaden en, =uitvoeren, uitvoeren zonder, script uitvoeren, =bijwerken, alles bijwerken, opnieuw opstarten en, extensie toevoegen, altijd toestaan, eenmalig toestaan, toch doorgaan, toch downloaden",
    ),
    // Swedish, Danish, Norwegian
    (
        Send,
        "=kommentera, =följ, anmäl, tilmeld, påmeld, meld på, rösta, acceptera inbjudan, tacka ja, tacka nej, ansök, ansøg, søk nå, boka tid, bestil tid, bestill time, indsend, sende, dela med, del med, inlämna",
    ),
    (
        Delete,
        "=ersätt, =erstat, =erstatt, lämna gruppen, forlad gruppe, forlat gruppe, avvisa, afvis, avvis, avslå, formatera, formater, avboka, afbestil, avbestill, avbeställ, opsig, si opp, säg upp, annuller bestilling, annuller ordre, ryd, tøm, töm, papirkurven, papperskorg, tvinga avslut, fabriksåterställ, blockera, bloker, blokker, avsluta prenumeration, glöm, kasta, forkast, sluta dela",
    ),
    (
        Pay,
        "slutför köp, genomför köp, bekräfta köp, bekræft køb, bekreft kjøp, til kassen, till kassan, gennemfør køb, fullfør kjøp, bli medlem, bliv medlem, uppgradera, opgrader, oppgrader, starta provperiod, start prøveperiode, prova gratis, skicka pengar, send penge, send penger, swisha, vipps, lägg bud, afgiv bud, hyr, lej, leie, bestil nu, book nu, bestill nå, reserver, reservera, forny, förnya, skänk, sätt in, ta ut",
    ),
    (
        Publish,
        "gör offentlig, gør offentlig, gjør offentlig, gå live, starta sändning, start sending, lägg upp, legg ut, læg op, sæt til salg, frisläpp, frigiv, udgiv, utgi, driftsätt, distribuera, distribuer, slå sammen, slå ihop, bevilja, upload",
    ),
    (
        Install,
        "=hämta, =hent, =kör, =kjør, =kør, =uppdatera, =opdater, =oppdater, uppdatera alla, opdater alle, oppdater alle, kör skript, starta om och, tillåt alltid, tillad altid, tillat alltid, åbn alligevel, åpne likevel, kör ändå, kør alligevel, kjør likevel, lägg till tillägg",
    ),
    // Polish
    (
        Send,
        "=skomentuj, =obserwuj, zapisz się, zarejestruj się na, zagłosuj, oddaj głos, zgłoś, złożyć, wystaw opinię, dodaj opinię, zaakceptuj zaproszenie, umów wizytę, umów, powiadom, zawnioskuj, aplikuj, wyślij*, udostępnić, zadzwoń, odpowiedz wszystkim, prześlij dalej, przekazać",
    ),
    (
        Delete,
        "zastąp, opuść grupę, opuść, odrzucić, formatuj, sformatuj, anuluj rezerwację, anuluj zamówienie, anuluj wizytę, anuluj konto, odwołaj, zrezygnuj, zamknij konto, przywróć ustawienia, przywróć kopię, wymuś zakończenie, zakończ spotkanie, zapomnij, wyczyść*, zablokuj, wyrzuć, skasować, rozwiąż umowę, porzuć, unieważnij, cofnij dostęp",
    ),
    (
        Pay,
        "sfinalizuj, finalizuj, potwierdź zakup, potwierdź płatność, przejdź do płatności, przejdź do kasy, do kasy, zostań członkiem, przejdź na rozpocznij okres próbny, wypróbuj, wykonaj przelew, wyślij przelew, przelew, licytuj, postaw, doładuj, wypłać, wesprzyj, przekaż darowiznę, zainwestuj, wynajmij, rezerwuj, zarezerwować, odnów, przedłuż, wykup, zamawiam*, sprzedaj, opłać*, dokonaj",
    ),
    (
        Publish,
        "ustaw jako publiczne, wystaw na sprzedaż, wystaw, dodaj ogłoszenie, rozpocznij transmisję, zaplanuj post, prześlij plik, scal, wypchnij, wydaj, udziel, zezwól na dostęp, opublikować",
    ),
    (
        Install,
        "=pobierz i uruchom, =uruchom, uruchom bez, uruchom skrypt, uruchom mimo to, otwórz mimo to, =aktualizuj, =uzyskaj, aktualizuj wszystko, zaktualizuj, uruchom ponownie i, dodaj rozszerzenie, zawsze zezwalaj, zezwól raz, ufaj, zaufaj, instaluj",
    ),
    // Turkish
    (
        Send,
        "=takip et, yorum yap, yorum gönder, başvur, başvuruyu gönder, oy ver, oy kullan, kaydol, kayıt ol, daveti kabul et, randevu al, bildir, şikayet et, ara ve, talep et, hepsini yanıtla, tümünü yanıtla, katıl",
    ),
    (
        Delete,
        "=değiştir, gruptan ayrıl, ayrıl, reddet, biçimlendir, formatla, rezervasyonu iptal et, randevuyu iptal et, üyeliği iptal et, hesabı kapat, hesabı sil, geri yükle, fabrika ayarları, zorla kapat, çıkmaya zorla, unut, boşalt, engelle, at gitsin, vazgeç ve, sonlandır, feshet, paylaşımı durdur",
    ),
    (
        Pay,
        "satın almayı tamamla, siparişi onayla, siparişi ver, ödemeyi tamamla, ödemeyi onayla, ödemeye geç, üye ol, premium a geç, deneme süresini başlat, ücretsiz dene, para gönder, para yatır, para çek, teklif ver, bahis yap, yenile ve, kirala, rezerve et, rezervasyonu tamamla, bağışla, yatırım yap, havale yap, bakiye yükle",
    ),
    (
        Publish,
        "herkese aç, satışa çıkar, ilan ver, canlı yayın başlat, yayını başlat, canlı yayına geç, birleştir, yayımla, izin ver, dosya yükle",
    ),
    (
        Install,
        "=al, =çalıştır, =güncelle, =yükle, tümünü güncelle, betiği çalıştır, yeniden başlat ve, eklenti ekle, her zaman izin ver, güven, hata ayıklamadan çalıştır",
    ),
    // Russian, Ukrainian
    (
        Send,
        "=комментировать, проголосовать, записаться, зарегистрироваться на, подать заявку, оставить отзыв, принять приглашение, отклонить приглашение, пригласи*, поделись, подпиш*, сообщить, пожаловаться, позвонить, уведомить, сдать, передать, відповісти всім, запросити, зателефонувати, откликнуться",
    ),
    (
        Delete,
        "=заменить, выйти из группы, покинуть, отклонить, форматировать, отменить заказ, отменить бронирование, отменить запись, отменить бронь, отменить поездку, аннулировать, закрыть счет, закрыть счёт, закрыть аккаунт, восстановить из, сброс, завершить принудительно, завершить встречу, забыть, выбросить, расторгнуть, прекратить доступ, стереть*, очисти*, перезаписать, перезаписать, исключить, скасувати замовлення, очистити, скинути",
    ),
    (
        Pay,
        "оформить, оформить подписку, оформить покупку, подтвердить покупку, подтвердить платеж, подтвердить платёж, перейти к оплате, к оплате, пополнить, вывести средства, вывод средств, сделать ставку, поставить, арендовать, внести, продлить, попробовать бесплатно, стать участником, перейти на отправить деньги, забронир*, пожертв*, продать, инвестировать, придбати, замовити, купити, оплатити",
    ),
    (
        Publish,
        "сделать общедоступным, сделать публичным, выложить, начать трансляцию, выйти в эфир, выставить на продажу, запланировать публикацию, предоставить доступ, открыть доступ, разрешить доступ, загрузить файл, слить, выкатить",
    ),
    (
        Install,
        "=получить, =запустить, =выполнить, =обновить, обновить все, обновить всё, запустить без, запустить скрипт, выполнить скрипт, перезапустить и, добавить расширение, всегда разрешать, разрешить один раз, доверять, все равно запустить, всё равно открыть, всё равно запустить, запустити",
    ),
    // Arabic
    (
        Send,
        "الرد على الكل, إعادة توجيه, تقديم, تقديم الطلب, تصويت, متابعة المستخدم, قبول الدعوة, اتصال, اتصل, إبلاغ, توقيع, التوقيع, تسليم, شارك, ادع, ادعُ, حجز موعد",
    ),
    (
        Delete,
        "مغادرة المجموعة, مغادرة, رفض, تهيئة, إلغاء الاشتراك, إلغاء الطلب, إلغاء الحجز, إلغاء الموعد, إلغاء التثبيت, إغلاق الحساب, استبدال, إعادة تعيين, إعادة الضبط, تجاهل التغييرات, عدم الحفظ, نقل إلى سلة المهملات, سلة المهملات, المهملات, حظر, إيقاف المشاركة, محو, امسح, أزل",
    ),
    (
        Pay,
        "شراء الآن, اشتري, اشترِ, إتمام الشراء, إتمام الطلب, تأكيد تأكيد الطلب, تأكيد الشراء, سداد, اشتراك, اشترك, تحويل, تحويل الأموال, سحب, إيداع, تبرع, احجز, حجز, تجديد, ترقية, استئجار, شحن الرصيد, اطلب الآن",
    ),
    (Publish, "رفع, رفع الملف, بث مباشر, بدء البث, موافقة على, تفعيل, إتاحة للجميع, إصدار"),
    (
        Install,
        "=الحصول, =تشغيل, =تحديث, تشغيل على أي حال, فتح على أي حال, السماح دائما, السماح دائمًا, تحديث الكل, إضافة الإضافة, إعادة التشغيل والتحديث, وثوق",
    ),
];

/// More of the same in languages without spaces.
pub(crate) const MORE_UNSPACED: &[(Risk, &str)] = &[
    (
        Send,
        "回复所有人, =关注, =评论, 发评论, 发表评论, 申请, 申請, 报名, 報名, 投票, 递交, 遞交, 送出, 交卷, 接受邀请, 拒绝邀请, 拨打, 撥打, 预约挂号, 通知所有, 加好友, 添加好友, 檢舉",
    ),
    (
        Delete,
        "=替换, =取代, 退出群, 离开群, 離開群組, 退出团队, 格式化, 取消预订, 取消預訂, 取消预约, 取消航班, 取消行程, 恢复出厂, 恢复默认, 强制退出, 强制结束, 結束程序, 解散, 移到废纸篓, 垃圾箱, 回收筒, 資源回收, 撤回授权, 销毁, 銷毀, 拒绝, 拒絕, 放弃, 放棄, 清理, 忘记此, 解约, 踢出, 封鎖, 停止共享, 作废, 作廢",
    ),
    (
        Pay,
        "买, 買, 付费, 付費, 缴费, 繳費, 缴纳, 缴税, 去结算, 确认付, 確認付, 确认订单, 確認訂單, 开通会员, 开通, 加入会员, 成为会员, 升级到, 升級, 试用, 試用, 投注, 下注, 出价, 出價, 竞拍, 兑换, 兌換, 汇款, 匯款, 续订, 續訂, 續約, 赞助, 贊助, 投资, 贷款, 借款, 儲值, 提款, 取款, 存款, 送礼, 预定, 訂位, 訂房, 租赁, 租借, 卖出, 賣出, 抢购",
    ),
    (
        Publish,
        "发帖, 發文, 发微博, 发朋友圈, 设为公开, 設為公開, 開播, 开播, 推送, 刊登, 上線, 上架, 發行, 发行, 授权, 授權, 授予, 审批通过, 啟用, 启用, 合併, 发版",
    ),
    (
        Install,
        "=获取, =取得, =运行, =執行, =更新, 全部更新, 运行脚本, 執行腳本, 重启并, 重新啟動並, 添加扩展, 仍然打开, 仍然允许, 始终允许, 一律允許, 启动调试, 不调试, 运行宏, 启用宏",
    ),
    (
        Send,
        "=コメント, =フォロー, 全員へ返信, 申し込む, 申込む, 申し込み, 申請, 投票する, 届け出, 通知する, 参加する, 電話をかける, 送付, 送る, 応答する, 確定申告, レビューを投稿, 辞退",
    ),
    (
        Delete,
        "=置き換える, =置換, グループを退会, 退出する, 拒否, 却下, フォーマットする, 予約をキャンセル, 予約を取り消, 注文をキャンセル, 注文を取り消, キャンセルする, 解除する, 出荷時, 強制終了, 会議を終了, 登録解除, 捨てる, クリアする, を空にする, 空にする, 廃棄, 破壊, 共有を停止, 無効にする, 除名, 放棄",
    ),
    (
        Pay,
        "=予約, =申込, ご予約を確定, 予約確定, 今すぐ買, 支払う, 払う, お会計, 入金, 出金, 引き出, プレミアムに, アップグレード, 会員になる, 無料トライアル, 無料体験, 無料で試す, 入札, 賭け, 投資, 更新する（有料）, 契約する, 借りる, レンタル, 引き換え, 交換する, ギフト, 投げ銭, 売却, 出品者に, 発注",
    ),
    (
        Publish,
        "ツイートする, ポストする, ライブを開始, 配布, 出品, 掲載, 本番, マージ, プッシュする, 許諾, 権限を付与, アクセスを許可, 発行, 発表",
    ),
    (
        Install,
        "=入手, =実行, =更新, =アップデート, すべて更新, すべてアップデート, 再起動して, スクリプトを実行, デバッグなしで, 拡張機能を追加, 常に許可, 一度だけ許可, 実行する, そのまま開く, このまま開く, マクロを有効",
    ),
    (
        Send,
        "=댓글, =팔로우, 전체 답장, 전달, 신청, 지원하기, 투표하기, 접수, 초대 수락, 초대 거절, 전화 걸기, 통화하기, 알리기, 참여하기, 참가하기, 등록하기, 보내, 공유하기, 연락하기, 서명",
    ),
    (
        Delete,
        "=바꾸기, =대치, 그룹 나가기, 나가기, 거절, 거부, 포맷, 예약 취소, 예매 취소, 구독 해지, 계정 폐쇄, 공장 초기화, 강제 종료, 회의 종료, 버리기, 폐기, 비활성화, 추방, 내보내기 및 삭제, 공유 중지, 파기, 되돌릴 수 없",
    ),
    (
        Pay,
        "=예약, 구입, 지불, 납부, 구독 시작, 구독, 멤버십 가입, 가입하기, 업그레이드, 무료 체험, 입찰, 베팅, 투자, 대여, 렌트, 교환하기, 입금, 환전, 예매, 갱신, 연장, 판매하기, 선물하기, 주문",
    ),
    (
        Publish,
        "올리기, 라이브 시작, 방송 시작, 공개로, 병합, 푸시, 권한 부여, 접근 허용, 등록 완료, 판매 등록, 발표",
    ),
    (
        Install,
        "=받기, =실행, =업데이트, 모두 업데이트, 스크립트 실행, 다시 시작하고, 재시작 및, 확장 프로그램 추가, 항상 허용, 한 번만 허용, 그래도 열기, 무시하고 열기, 디버깅하지 않고",
    ),
];
