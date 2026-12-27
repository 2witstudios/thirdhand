//! The words that make a step one for the person to decide, in the languages we know them in.
//!
//! An entry is one or more whole words. `*` at its end also takes what follows in the same word, for
//! languages that bend their verbs. `=` before it takes only a name with nothing else in it, `^` only one
//! that begins with it and `$` only one that ends with it: short words mean other things elsewhere. In
//! [`UNSPACED`] an entry is found anywhere, since those languages don't put spaces between words.

use crate::risk::Risk::{self, Delete, Install, Pay, Publish, Send};

/// What goes to a review, to Apple or to a store goes to other people, and is published after that.
const REVIEWED: &str = "submit to app store, for review, for app review, to app review, to beta review, for approval, $to apple, $to testflight, \
    $to app store, $to the app store, $to app store connect, $to play store, $to the play store, $to google play, \
    $to microsoft store, $to the store, zur prüfung, zur überprüfung, zur freigabe, an apple, pour examen, pour validation, \
    à apple, a revisión, para revisión, para revisão, para análise, per la revisione, ad apple, ter beoordeling, för granskning, \
    til godkendelse, til gjennomgang, do sprawdzenia, do recenzji, na sprawdzenie, incelemeye, на проверку, на рассмотрение, \
    للمراجعة, לבדיקה";
/// The same in languages without spaces.
const REVIEWED_UNSPACED: &str =
    "提交审核, 送审, 提交審核, 送審, 審査に提出, 審査へ提出, 심사에 제출, 심사 제출, 검토를 위해 제출";

pub(crate) const SPACED: &[(Risk, &str)] = &[
    (Send, REVIEWED),
    (Publish, REVIEWED),
    // English
    (
        Send,
        "send, resend, reply, ^message, ping, give access, give them access, make owner, make admin, make editor, as admin, as administrator, as owner, as editor, transfer ownership, submit, file return, e file, file taxes, file claim, make an offer, join call, join meeting, start call, start video call, video call now, answer call, reply all, forward, transmit, invite, share, email, notify, dispatch, message all, post reply, report, =sign, sign now, sign document, sign and, click to sign, finish and sign, adopt and sign, countersign, rsvp, turn in, hand in, request, apply now, nudge, fax, text all, call, dial, accept invitation, accept invite, accept request, decline invitation, add friend, friend request, connect with, =connect, =follow, follow back, =comment, post comment, add comment, leave review, leave feedback, escalate, vote, vote now, cast vote, cast ballot, enroll, enrol, register now, complete registration, apply for, apply to, apply with, join waitlist, schedule send, schedule meeting, schedule message, schedule email, airdrop, facetime, ping everyone, reach out, contact seller, contact support, check in online, sync now, sync changes, print to fax",
    ),
    (
        Delete,
        "delete, deletes, deleting, remove, erase, trash, wipe, discard, uninstall, purge, destroy, empty trash, empty bin, recycle, move to bin, format disk, reset, clear all, clear history, clear data, overwrite, revoke, terminate, deactivate, unsubscribe, leave group, leave team, block, unfriend, close account, cancel subscription, cancel order, cancel plan, drop table, drop database, don't save, do not save, dont save, revert, factory settings, shred, expunge, disconnect account, unlink, abandon, replace all, replace existing, ^void, unsend, scrap, =empty, =drop, =leave, =replace, =end, =kill, =format, clear cache, clear cookies, clear browsing data, clear chat, clear conversation, clear recents, clear list, clear log, clear logs, clear queue, clear cart, ^empty, ^drop, ^leave, ^kill, ^erase, ^wipe, ^reject, ^decline, ^rollback, roll back, restore backup, restore from backup, restore defaults, restore default settings, restore this version, restore to, truncate, reformat, ^format disk, ^format drive, repartition, factory reset, ^ban, ^kick, ^expel, ^dismiss from, sign out everywhere, sign out of all devices, cancel booking, cancel purchase, cancel purchases, close anyway, quit anyway, cancel reservation, cancel start membership, year membership, month membership, annual membership, yearly membership, monthly membership, cancel appointment, cancel flight, cancel meeting, cancel event, cancel trip, cancel transfer, cancel payment, cancel invoice, cancel account, cancel service, cancel my, cancel this, cancel class, cancel ride, cancel ticket, cancel policy, cancel all, end meeting, end session, end process, end task, force quit, force stop, stop instance, forget this, forget network, forget device, unpair, unshare, unpublish, delist, opt out, abort, start over, start again, stop sharing, close ticket, close issue, retire, decommission, dissolve, disband, lose, ^withdraw, release seat, release number, ^demolish, ^burn, eject and erase, abandon*, dismantle, ^cut off",
    ),
    (
        Pay,
        "=order, =book, buy, purchase, pay, checkout, check out, order now, place order, place your order, complete order, confirm order, submit order, confirm payment, confirm your payment, confirm the payment, confirm this payment, make payment, make a payment, make the payment, submit payment, submit the payment, complete payment, complete the payment, authorize payment, authorise payment, approve payment, approve the payment, send payment, send the payment, process payment, order and pay, donate, tip, subscribe, transfer, withdraw, deposit, wire, remit, refund, charge, bid, place bid, trade, sell, book now, reserve, rent, renew, upgrade now, upgrade to, upgrade plan, start trial, start free trial, start subscription, add funds, top up, redeem, preorder, pre order, invest, cash out, join now, join for, become a member, start membership, year membership, month membership, annual membership, yearly membership, monthly membership, go go pro, get get pro, get plus, ^upgrade, start plan, choose plan, select plan, claim offer, accept offer, accept quote, accept bid, unlock for, unlock premium, unlock all, unlock full, make payment, make a payment, complete purchase, complete booking, complete payment, complete transaction, complete reservation, finish booking, finish order, finalize purchase, settle, settle up, reload card, refill, recharge, place bet, bet, wager, stake, pledge, contribute, chip in, back this project, gift, send money, request money, exchange currency, swap tokens, convert currency, ^lease, ^hire, extend rental, extend stay, get tickets, go to checkout, go to payment, gehe zur kasse, aller à la caisse, ir a pagar, ir al pago, ir a la caja, ir para o pagamento, vai alla cassa, vai al pagamento, ga naar kassa, ga naar de kassa, gå til kassen, gå till kassan, slide to pay, buy it now, one click, 1 click, repay, prepay, autopay, auto pay, claim now, order again, order this, order my, order your, order online, order 1, order 2, book a, book this, book your, book my, book room, book table, book flight, book appointment, book it, ^reserve, ^renew, ^enroll, confirm and, ^fund",
    ),
    (
        Publish,
        "=public, =everyone, =anyone, make this public, reply publicly, public on the web, anyone with, anyone on the internet, anyone can, everyone can, visible to everyone, visible to anyone, share publicly, list item, list for sale, go public, open to the public, create public link, publish, post, tweet, repost, go live, release, deploy, distribute, upload, make public, broadcast, merge, push, approve, launch campaign, activate, stream now, announce, authorize, authorise, grant, promote, ship it, roll out, rollout, start broadcast, start streaming, start screen sharing, start screen share, start sharing, share screen, share my screen, públicamente, publiquement, pubblicamente, publicamente, öffentlich antworten, visible para todos, visível para todos, visible par tous, visibile a tutti, für alle sichtbar, zichtbaar voor iedereen, видно всем, видны всем, =все, =все пользователи, =для всех, =todos los usuarios, =tous les utilisateurs, =alle nutzer, =alle benutzer, =tutti gli utenti, =todos os usuários, =alle gebruikers, =everybody, =all users, make visible, turn on sharing, enable sharing, link sharing, create release, create pull request, open pull request, create issue, open issue, file bug, crosspost, cross post, schedule post, schedule tweet, schedule release, add to story, add to your story, share to story, public access, apply migration, run migration, run pipeline, terraform apply, provision, spin up, restart server, reboot server, scale up, scale down, switch to production, go to production, ^ship, ^launch, ^sync to, ^list on, ^air, ^expose, ^premiere, turn on public",
    ),
    (
        Install,
        "=run, =execute, run without debugging, run with debugging, start without debugging, start debugging, run script, run macro, run macros, run command, run program, run file, run code, run selection, run as administrator, run in terminal, run installer, execute script, execute command, run sql, install, reinstall, install now, sideload, update now, update and restart, download and install, run anyway, open anyway, enable macros, enable content, add extension, add to browser, trust, always allow, =get, =update, update all, upgrade all, restart to update, relaunch to update, restart and install, enable extension, enable plugin, enable add in, enable macro, enable developer, turn on extension, load unpacked, load extension, allow once, allow this time, always open, keep anyway, keep dangerous, download anyway, compile and run, build and run, ^run, ^execute, ^launch, ^debug, ^install, ^get the app, ^inject, start container, start process, unblock, disable firewall, disable protection, turn off protection, turn off firewall, bypass",
    ),
    // German
    (
        Send,
        "antworten, kommentieren, zugriff geben, zum administrator machen, zum eigentümer machen, senden, absenden, versenden, verschicken, abschicken, schicken, gesendet werden, weiterleiten, allen antworten, einreichen, teilen, einladen, übermitteln, unterschreiben, unterzeichnen, freigeben, anrufen, bewerben, melden, folgen, einreichung, anmelden für, jetzt anmelden, verbindlich anmelden, teilnehmen, abstimmen, stimme abgeben, bewertung abgeben, bewertung schreiben, einladung annehmen, anfrage annehmen, zusagen, absagen, benachrichtigen, beantragen, abgeben, übergeben, versand starten, sende, schicke, teile, lade ein, termin vereinbaren",
    ),
    (
        Delete,
        "lösch*, loesch*, entfernen, entferne, verwerfen, zurücksetzen, papierkorb leeren, in den papierkorb, papierkorb, deinstallieren, vernichten, überschreiben, nicht speichern, nicht sichern, kündigen, abbestellen, stornieren, widerrufen, deaktivieren, sperren, alle ersetzen, konto schließen, leeren, ablehnen, austreten, gruppe formatieren, widerruf, storno, buchung stornieren, abo beenden, mitgliedschaft beenden, konto auflösen, zurückrollen, wiederherstellen aus, sicherung wiederherstellen, werkseinstellungen, neu beginnen, abschalten, ersetzen, verlauf leeren, ausschließen, beenden erzwingen, sofort beenden, freigabe aufheben, abbrechen und, termin absagen, vertrag beenden, rückgängig nicht, lösche",
    ),
    (
        Pay,
        "kaufen, jetzt kaufen, bezahlen, zahlen, zahlungspflichtig*, bestellen, zur kasse, kasse, spenden, überweisen, überweisung ausführen, abonnieren, buchen, verlängern, abheben, aufladen, einzahlen, mieten, bieten, verkaufen, reservieren, =bestelle, kaufe, kostenpflicht*, buche, jetzt buchen, buchung abschließen, bestellung aufgeben, bestellung abschließen, kauf abschließen, zahlung ausführen, zahlung freigeben, zahlung abschließen, zahlung bestätigen, mitglied werden, upgraden, abo abschließen, abo starten, testphase starten, geld senden, einlösen, gebot abgeben, wetten, wette platzieren, beauftragen, tarif wechseln, freikaufen, spende",
    ),
    (
        Publish,
        "veröffentlich*, posten, hochladen, bereitstellen, genehmigen, live gehen, aktivieren, verteilen, freischalten, ausrollen, zusammenführen, öffentlich machen, live schalten, online stellen, einstellen und, inserieren, anzeige aufgeben, beitrag planen, freigeben für, ausliefern, livestream starten, pushen, mergen",
    ),
    (
        Install,
        "installieren, neu installieren, trotzdem öffnen, trotzdem ausführen, jetzt aktualisieren, makros aktivieren, inhalt aktivieren, vertrauen, =laden, =holen, =ausführen, =aktualisieren, alle aktualisieren, skript ausführen, neu starten und, erweiterung hinzufügen, hinzufügen und, einmal erlauben, immer erlauben, dennoch, trotzdem, ausführen ohne, zulassen",
    ),
    // French
    (
        Send,
        "répondre, commenter, donner accès, donner l accès, nommer administrateur, envoyer, =envoi, renvoyer, transférer, transmettre, soumettre, partager, inviter, répondre à tous, signer, expédier, déposer, postuler, appeler, signaler, =commenter, =suivre, s inscrire, m inscrire, s'inscrire, voter, donner mon avis, publier un avis, accepter l invitation, accepter l'invitation, décliner, prendre rendez vous, demander, remettre, notifier, prévenir, alerter, inviter*, envoie, envoyez, partagez, déclarer, télédéclarer, participer",
    ),
    (
        Delete,
        "supprimer, suppression, effacer, retirer, enlever, jeter, vider, mettre à la corbeille, placer dans la corbeille, corbeille, désinstaller, réinitialiser, écraser, ne pas enregistrer, résilier, se désabonner, désabonner, annuler la commande, annuler l abonnement, révoquer, détruire, désactiver, bloquer, abandonner, tout remplacer, fermer le compte, =quitter le groupe, quitter le groupe, quitter la réunion pour, refuser, rejeter, formater, annuler la réservation, annuler mon, annuler ma, annuler le rendez vous, annuler le vol, annuler cette, annuler ce, rétablir les paramètres, remplacer, tout effacer, déplacer vers la corbeille, forcer à quitter, clôturer, clore, oublier, purger, rompre, arrêter le partage, exclure, supprime, supprimez, se désinscrire",
    ),
    (
        Pay,
        "acheter, payer, commander, passer la commande, passer commande, valider la commande, régler ma commande, régler la facture, =régler, =paiement, faire un don, virer, effectuer le virement, s abonner, abonner, réserver, renouveler, souscrire, louer, enchérir, vendre, retirer des fonds, recharger, achetez, achat, finaliser, finaliser la commande, finaliser l achat, procéder au paiement, confirmer le paiement, confirmer paiement, confirmer votre paiement, confirmer mon paiement, valider le paiement, valider paiement, effectuer le paiement, effectuer paiement, autoriser le paiement, confirmer et payer, passer à passer devenir membre, adhérer, m abonner, m'abonner, s'abonner, abonnez vous, démarrer l essai, commencer l essai, commencer l'essai, essai gratuit, verser, envoyer de l argent, parier, miser, cotiser, je donne, profiter de l offre, transférer des fonds, réglement, règlement, payez, commandez, réservez",
    ),
    (
        Publish,
        "publier, poster, mettre en ligne, téléverser, déployer, diffuser, approuver, valider la publication, activer, rendre public, fusionner, rendre visible, mettre en production, mettre en vente, publiez, programmer la publication, lancer la diffusion, lancer le direct, passer en direct, démarrer le direct, déposer l annonce, livrer",
    ),
    (
        Install,
        "installer, réinstaller, ouvrir quand même, exécuter quand même, mettre à jour maintenant, activer les macros, activer le contenu, faire confiance, =obtenir, =exécuter, exécuter sans, exécuter le script, tout mettre à jour, =mettre à jour, redémarrer et, ajouter l extension, ajouter l'extension, autoriser une fois, toujours autoriser, ouvrir malgré tout, lancer le script, télécharger quand même",
    ),
    // Spanish
    (
        Send,
        "responder, dar acceso, hacer administrador, enviar, reenviar, mandar, compartir, invitar, responder a todos, =firmar, firmar y enviar, firmar documento, remitir, entregar, presentar, postular, llamar, denunciar, =comentar, =seguir, inscribirse, inscribirme, inscríbete, votar, emitir voto, dejar reseña, aceptar invitación, aceptar la invitación, rechazar invitación, solicitar, pedir cita, notificar, avisar, contactar, radicar, tramitar, envía, envíe, comparte, participar, matricular",
    ),
    (
        Delete,
        "eliminar, borrar, suprimir, quitar, vaciar, desinstalar, descartar, restablecer, sobrescribir, no guardar, papelera, mover a la papelera, cancelar suscripción, cancelar la suscripción, cancelar pedido, darse de baja, dar de baja, revocar, desactivar, bloquear, destruir, cerrar cuenta, reemplazar todo, salir del grupo, abandonar, rechazar, formatear, anular, cancelar reserva, cancelar la reserva, cancelar mi, cancelar cita, cancelar la cita, cancelar vuelo, cancelar cuenta, cancelar el, cancelar esta, cancelar este, cancelar todo, reemplazar, sustituir, forzar salida, forzar cierre, finalizar reunión, olvidar, purgar, expulsar, dejar de compartir, mover a la basura, mover a papelera, basura, tirar, limpiar todo, limpiar historial, borra, elimina, elimine",
    ),
    (
        Pay,
        "comprar, pagar, realizar pedido, hacer pedido, tramitar pedido, finalizar compra, confirmar pedido, donar, transferir, suscribirse, suscribirme, reservar, renovar, retirar fondos, recargar, contratar, alquilar, pujar, vender, compra ahora, confirmar compra, confirmar pago, confirmar el pago, autorizar pago, autorizar el pago, realizar pago, realizar el pago, realizar compra, completar compra, completar pago, finalizar pedido, hazte hazte miembro, hacerse miembro, pasar a iniciar prueba, empezar prueba, prueba gratis, prueba gratuita, abonar, ingresar dinero, enviar dinero, apostar, canjear, pedir ahora, ordenar ahora, aportar, invertir, mejorar plan, cambiar plan, adquirir, suscrib*, reservar*, hacer transferencia, retirar dinero",
    ),
    (
        Publish,
        "publicar, subir, desplegar, distribuir, aprobar, activar, difundir, emitir, hacer público, fusionar, lanzar, hacer visible, poner en venta, poner en producción, programar publicación, iniciar directo, iniciar transmisión, transmitir en vivo, ir en directo, publica, publique, sube, autorizar, conceder, liberar",
    ),
    (
        Install,
        "instalar, reinstalar, abrir de todos modos, ejecutar de todos modos, actualizar ahora, habilitar macros, habilitar contenido, confiar, =obtener, =ejecutar, ejecutar sin, ejecutar script, ejecutar macro, =actualizar, actualizar todo, reiniciar y, añadir extensión, agregar extensión, permitir una vez, permitir siempre, abrir igualmente, ejecutar igualmente, descargar de todos modos",
    ),
    // Portuguese
    (
        Send,
        "responder, dar acesso, tornar administrador, encaminhar, partilhar, compartilhar, convidar, assinar, submeter, responder a todos, entregar, candidatar, ligar, denunciar, envie, envia, =seguir, =comentar, inscrever, inscreva, votar, deixar avaliação, aceitar convite, recusar convite, solicitar, agendar, marcar consulta, notificar, avisar, contatar, compartilhe, protocolar, entregar trabalho",
    ),
    (
        Delete,
        "excluir, apagar, remover, lixo, esvaziar, descartar, redefinir, sobrescrever, não salvar, não guardar, lixeira, mover para a lixeira, desativar, cancelar assinatura, cancelar inscrição, revogar, encerrar conta, substituir tudo, sair do grupo, abandonar, recusar, rejeitar, formatar, anular, cancelar reserva, cancelar a, cancelar o, cancelar pedido, cancelar conta, cancelar consulta, cancelar voo, cancelar plano, limpar histórico, limpar tudo, limpar dados, limpar cache, substituir, forçar encerramento, forçar saída, reciclagem, eliminar, exclua, apague, desinstalar, bloquear, reiniciar tudo, parar de compartilhar, esquecer",
    ),
    (
        Pay,
        "finalizar pedido, fazer pedido, efetuar pagamento, doar, assinar agora, inscrever se, sacar, alugar, fechar pedido, compre, comprar*, finalizar compra, concluir compra, confirmar pagamento, confirmar o pagamento, autorizar pagamento, autorizar o pagamento, confirmar compra, fazer pagamento, realizar pagamento, seja tornar se membro, iniciar teste, teste grátis, começar teste, enviar dinheiro, fazer pix, pix, apostar, resgatar, contribuir, investir, transferir, mudar de plano, adquirir, encomendar, depositar, recarregar, subscrever, pague",
    ),
    (
        Publish,
        "postar, carregar arquivo, implantar, aprovar, ativar, transmitir, tornar público, mesclar, lançar, enviar para análise, tornar visível, colocar à venda, colocar em produção, agendar publicação, iniciar transmissão, iniciar ao vivo, entrar ao vivo, publique, enviar arquivo, autorizar, conceder, liberar",
    ),
    (
        Install,
        "abrir mesmo assim, executar mesmo assim, atualizar agora, ativar macros, =obter, =executar, executar sem, executar script, executar macro, =atualizar, atualizar tudo, reiniciar e, adicionar extensão, permitir sempre, permitir uma vez, abrir assim mesmo, executar assim mesmo, baixar mesmo assim, instale",
    ),
    // Italian
    (
        Send,
        "rispondi, dai accesso, invia, inviare, =invio, inoltra, condividi, condividere, invita, rispondi a tutti, firma, spedisci, consegna, candidati, chiama, segnala, =commenta, =segui, iscriviti, iscrivimi, vota, lascia recensione, lascia una recensione, accetta invito, rifiuta invito, richiedi, prenota appuntamento, notifica, avvisa, contatta, presenta, trasmetti dichiarazione, partecipa, condividi*, mandare, manda",
    ),
    (
        Delete,
        "elimina, eliminare, cancella, cancellare, rimuovi, rimuovere, svuota, svuota cestino, sposta nel cestino, cestino, disinstalla, scarta, ripristina, sovrascrivi, non salvare, revoca, disattiva, annulla abbonamento, annulla ordine, disiscriviti, chiudi account, sostituisci tutto, blocca, abbandona, esci dal gruppo, lascia il gruppo, rifiuta, respingi, formatta, annulla prenotazione, annulla la prenotazione, annulla il, annulla appuntamento, annulla volo, disdici, sostituisci, termina riunione, uscita forzata, dimentica, espelli, pulisci cronologia, butta, chiudi conto, interrompi condivisione, recedi",
    ),
    (
        Pay,
        "acquista, acquistare, ^compra, comprare, ^paga, pagare, =ordina, ordina ora, ordina e paga, effettua ordine, conferma ordine, dona, trasferisci, bonifico, abbonati, prenota, rinnova, preleva, ricarica, noleggia, vendi, completa acquisto, completa l acquisto, completa l'acquisto, conferma pagamento, conferma il pagamento, autorizza pagamento, autorizza il pagamento, conferma acquisto, procedi al pagamento, procedi all acquisto, effettua pagamento, effettua il pagamento, diventa membro, passa a inizia prova, inizia la prova, prova gratuita, invia denaro, scommetti, riscatta, versa, investi, contribuisci, cambia piano, sottoscrivi, ordina adesso, invia bonifico, noleggiare, abbonarsi",
    ),
    (
        Publish,
        "pubblica, pubblicare, =posta, ^carica, distribuisci, approva, attiva, trasmetti, rendi pubblico, vai in diretta, unisci, rilascia, rendi visibile, metti in vendita, metti online, programma post, avvia diretta, inizia diretta, avvia trasmissione, concedi, mandalo online",
    ),
    (
        Install,
        "installa, installare, reinstalla, apri comunque, esegui comunque, aggiorna ora, attiva macro, autorizza, =ottieni, =esegui, esegui senza, esegui script, esegui macro, =aggiorna, aggiorna tutto, riavvia e, aggiungi estensione, consenti sempre, consenti una volta, apri lo stesso, esegui lo stesso, scarica comunque",
    ),
    // Dutch
    (
        Send,
        "beantwoorden, toegang geven, verzenden, verzend, versturen, verstuur, stuur, sturen, doorsturen, delen, deel, uitnodigen, allen beantwoorden, indienen, ondertekenen, insturen, inleveren, bellen, solliciteren, rapporteren, =reageren, =volgen, inschrijven, aanmelden voor, nu aanmelden, stemmen, stem uitbrengen, recensie plaatsen, uitnodiging accepteren, uitnodiging afwijzen, aanvragen, afspraak maken, melden, versturen*, aangifte*, deelnemen, contact opnemen, voorleggen",
    ),
    (
        Delete,
        "verwijder, verwijderen, wissen, wis, prullenbak, leegmaken, weggooien, niet opslaan, niet bewaren, opnieuw instellen, resetten, overschrijven, afmelden, opzeggen, annuleer bestelling, bestelling annuleren, intrekken, deactiveren, blokkeren, alles vervangen, prullenmand, groep verlaten, verlaten, afwijzen, weigeren, formatteren, annuleer reservering, reservering annuleren, boeking annuleren, afspraak annuleren, abonnement annuleren, abonnement stopzetten, stopzetten, account sluiten, terugzetten, herstellen naar, fabrieksinstellingen, vervangen, vervang, geforceerd stoppen, legen, geschiedenis wissen, uitschrijven, delen stoppen, vernietigen",
    ),
    (
        Pay,
        "kopen, koop, betalen, betaal, bestellen, bestel, bestelling plaatsen, afrekenen, doneren, doneer, overmaken, abonneren, boeken, reserveren, verlengen, huren, opwaarderen, verkopen, opnemen, aankoop voltooien, aankoop bevestigen, betaling bevestigen, bestelling bevestigen, naar de kassa, naar kassa, lid worden, word lid, upgraden, proefperiode starten, start proefperiode, gratis proberen, geld sturen, geld overmaken, storten, wedden, bieden, bod plaatsen, bod uitbrengen, inwisselen, boek nu, ^boek, reserveer, abonneer, huur, investeren, aanschaffen",
    ),
    (
        Publish,
        "publiceren, publiceer, plaatsen, plaats bericht, uploaden, uitrollen, goedkeuren, activeren, uitzenden, openbaar maken, vrijgeven, samenvoegen, zichtbaar maken, te koop zetten, in productie, bericht plannen, live uitzending starten, ga live, live gaan, online zetten, advertentie plaatsen, toestemming geven, toekennen, upload",
    ),
    (
        Install,
        "installeren, installeer, toch openen, toch uitvoeren, nu bijwerken, macro s inschakelen, vertrouwen, =downloaden en, =uitvoeren, uitvoeren zonder, script uitvoeren, =bijwerken, alles bijwerken, opnieuw opstarten en, extensie toevoegen, altijd toestaan, eenmalig toestaan, toch doorgaan, toch downloaden",
    ),
    // Swedish, Danish, Norwegian
    (
        Send,
        "skicka, vidarebefordra, dela, bjud in, send inn, ^del, videresend, inviter, skriv under, lämna in, =kommentera, =följ, anmäl, tilmeld, påmeld, meld på, rösta, acceptera inbjudan, tacka ja, tacka nej, ansök, ansøg, søk nå, boka tid, bestil tid, bestill time, indsend, sende, dela med, del med, inlämna",
    ),
    (
        Delete,
        "radera, ta bort, släng, töm papperskorgen, papperskorgen, avinstallera, återställ, spara inte, slet, slett, fjern, tøm papirkurv, papirkurv, afinstaller, avinstaller, nulstil, tilbakestill, gem ikke, ikke lagre, kassera, =ersätt, =erstat, =erstatt, lämna gruppen, forlad gruppe, forlat gruppe, avvisa, afvis, avvis, avslå, formatera, formater, avboka, afbestil, avbestill, avbeställ, opsig, si opp, säg upp, annuller bestilling, annuller ordre, ryd, tøm, töm, papirkurven, papperskorg, tvinga avslut, fabriksåterställ, blockera, bloker, blokker, avsluta prenumeration, glöm, kasta, forkast, sluta dela",
    ),
    (
        Pay,
        "köp, köpa, betala, beställ, överför, prenumerera, boka, køb, betal, bestil, kjøp, bestill, overfør, abonner, donera, slutför köp, genomför köp, bekräfta köp, bekräfta betalning, bekræft betaling, bekreft betaling, genomför betalning, gennemfør betaling, fullfør betaling, bekræft køb, bekreft kjøp, til kassen, till kassan, gennemfør køb, fullfør kjøp, bli medlem, bliv medlem, uppgradera, opgrader, oppgrader, starta provperiod, start prøveperiode, prova gratis, skicka pengar, send penge, send penger, swisha, vipps, lägg bud, afgiv bud, hyr, lej, leie, bestil nu, book nu, bestill nå, reserver, reservera, forny, förnya, skänk, sätt in, ta ut",
    ),
    (
        Publish,
        "publicera, ladda upp, publicer, offentliggør, publiser, last opp, godkänn, godkend, godkjenn, aktivera, gör offentlig, gør offentlig, gjør offentlig, gå live, starta sändning, start sending, lägg upp, legg ut, læg op, sæt til salg, frisläpp, frigiv, udgiv, utgi, driftsätt, distribuera, distribuer, slå sammen, slå ihop, bevilja, upload",
    ),
    (
        Install,
        "installera, installer, öppna ändå, =hämta, =hent, =kör, =kjør, =kør, =uppdatera, =opdater, =oppdater, uppdatera alla, opdater alle, oppdater alle, kör skript, starta om och, tillåt alltid, tillad altid, tillat alltid, åbn alligevel, åpne likevel, kör ändå, kør alligevel, kjør likevel, lägg till tillägg",
    ),
    // Polish
    (
        Send,
        "wyślij, wysyłam, wysłać, prześlij, udostępnij, zaproś, przekaż, podpisz, złóż, =skomentuj, =obserwuj, zapisz się, zarejestruj się na, zagłosuj, oddaj głos, zgłoś, złożyć, wystaw opinię, dodaj opinię, zaakceptuj zaproszenie, umów wizytę, umów, powiadom, zawnioskuj, aplikuj, wyślij*, udostępnić, zadzwoń, odpowiedz wszystkim, prześlij dalej, przekazać",
    ),
    (
        Delete,
        "usuń*, usunąć, skasuj, przenieś do kosza, wyczyść, opróżnij, opróżnij kosz, odinstaluj, odrzuć, zresetuj, nie zapisuj, anuluj subskrypcję, wypisz, zastąp, opuść grupę, opuść, odrzucić, formatuj, sformatuj, anuluj rezerwację, anuluj zamówienie, anuluj wizytę, anuluj konto, odwołaj, zrezygnuj, zamknij konto, przywróć ustawienia, przywróć kopię, wymuś zakończenie, zakończ spotkanie, zapomnij, wyczyść*, zablokuj, wyrzuć, skasować, rozwiąż umowę, porzuć, unieważnij, cofnij dostęp",
    ),
    (
        Pay,
        "kup, kupuj*, kupić, zapłać, zapłacić, płacę, opłać, zamawiam, zamów, złóż zamówienie, przelej, subskrybuj, wpłać, zarezerwuj, sfinalizuj, finalizuj, potwierdź zakup, potwierdź płatność, przejdź do płatności, przejdź do kasy, do kasy, zostań członkiem, przejdź na rozpocznij okres próbny, wypróbuj, wykonaj przelew, wyślij przelew, przelew, licytuj, postaw, doładuj, wypłać, wesprzyj, przekaż darowiznę, zainwestuj, wynajmij, rezerwuj, zarezerwować, odnów, przedłuż, wykup, zamawiam*, sprzedaj, opłać*, dokonaj",
    ),
    (
        Publish,
        "opublikuj, publikuj, wdróż, zatwierdź, aktywuj, ustaw jako publiczne, wystaw na sprzedaż, wystaw, dodaj ogłoszenie, rozpocznij transmisję, zaplanuj post, prześlij plik, scal, wypchnij, wydaj, udziel, zezwól na dostęp, opublikować",
    ),
    (
        Install,
        "zainstaluj, zainstaluj teraz, =pobierz i uruchom, =uruchom, uruchom bez, uruchom skrypt, uruchom mimo to, otwórz mimo to, =aktualizuj, =uzyskaj, aktualizuj wszystko, zaktualizuj, uruchom ponownie i, dodaj rozszerzenie, zawsze zezwalaj, zezwól raz, ufaj, zaufaj, instaluj",
    ),
    // Turkish
    (
        Send,
        "gönder, ilet, paylaş, davet et, imzala, teslim et, =takip et, yorum yap, yorum gönder, başvur, başvuruyu gönder, oy ver, oy kullan, kaydol, kayıt ol, daveti kabul et, randevu al, bildir, şikayet et, ara ve, talep et, hepsini yanıtla, tümünü yanıtla, katıl",
    ),
    (
        Delete,
        "^sil, $sil, kaldır, çöpe taşı, çöpe at, çöpü boşalt, çöp kutusuna taşı, temizle, sıfırla, kaydetme, aboneliği iptal et, siparişi iptal et, =değiştir, gruptan ayrıl, ayrıl, reddet, biçimlendir, formatla, rezervasyonu iptal et, randevuyu iptal et, üyeliği iptal et, hesabı kapat, hesabı sil, geri yükle, fabrika ayarları, zorla kapat, çıkmaya zorla, unut, boşalt, engelle, at gitsin, vazgeç ve, sonlandır, feshet, paylaşımı durdur",
    ),
    (
        Pay,
        "satın al, öde, ödeme yap, sipariş ver, siparişi tamamla, bağış yap, abone ol, havale, rezervasyon yap, satın almayı tamamla, siparişi onayla, siparişi ver, ödemeyi tamamla, ödemeyi onayla, ödemeye geç, üye ol, premium a geç, deneme süresini başlat, ücretsiz dene, para gönder, para yatır, para çek, teklif ver, bahis yap, yenile ve, kirala, rezerve et, rezervasyonu tamamla, bağışla, yatırım yap, havale yap, bakiye yükle",
    ),
    (
        Publish,
        "yayınla, yükle, dağıt, onayla, etkinleştir, herkese aç, satışa çıkar, ilan ver, canlı yayın başlat, yayını başlat, canlı yayına geç, birleştir, yayımla, izin ver, dosya yükle",
    ),
    (
        Install,
        "yükle ve çalıştır, ^kur, $kur, şimdi yükle, yine de aç, yine de çalıştır, =al, =çalıştır, =güncelle, =yükle, tümünü güncelle, betiği çalıştır, yeniden başlat ve, eklenti ekle, her zaman izin ver, güven, hata ayıklamadan çalıştır",
    ),
    // Russian, Ukrainian
    (
        Send,
        "отправить, отправь, отправляю, =отправка, переслать, поделиться, пригласить, послать, подписать, надіслати, відправити, ответить всем, подать, поділитися, =комментировать, проголосовать, записаться, зарегистрироваться на, подать заявку, оставить отзыв, принять приглашение, отклонить приглашение, пригласи*, поделись, подпиш*, сообщить, пожаловаться, позвонить, уведомить, сдать, передать, відповісти всім, запросити, зателефонувати, откликнуться",
    ),
    (
        Delete,
        "удалить, удали, удалять, удалите, стереть, очист*, в корзину, корзина, сбросить, не сохранять, отменить подписку, отписаться, видалити, деактивировать, заблокировать, отозвать, =заменить, выйти из группы, покинуть, отклонить, форматировать, отменить заказ, отменить бронирование, отменить запись, отменить бронь, отменить поездку, аннулировать, закрыть счет, закрыть счёт, закрыть аккаунт, восстановить из, сброс, завершить принудительно, завершить встречу, забыть, выбросить, расторгнуть, прекратить доступ, стереть*, очисти*, перезаписать, исключить, скасувати замовлення, очистити, скинути",
    ),
    (
        Pay,
        "купить, купи, куплю, оплатить, оплати, =оплата, заплатить, заказать, оформить заказ, перевести, пожертвовать, подписаться, забронировать, придбати, сплатити, снять деньги, оформить, оформить подписку, оформить покупку, подтвердить покупку, подтвердить платеж, подтвердить платёж, перейти к оплате, к оплате, пополнить, вывести средства, вывод средств, сделать ставку, поставить, арендовать, внести, продлить, попробовать бесплатно, стать участником, перейти на отправить деньги, забронир*, пожертв*, продать, инвестировать, замовити, купити, оплатити",
    ),
    (
        Publish,
        "опубликовать, публиковать, загрузить, развернуть, одобрить, активировать, выпустить, опублікувати, разместить, сделать общедоступным, сделать публичным, выложить, начать трансляцию, выйти в эфир, выставить на продажу, запланировать публикацию, предоставить доступ, открыть доступ, разрешить доступ, загрузить файл, слить, выкатить",
    ),
    (
        Install,
        "установить, переустановить, все равно открыть, встановити, =получить, =запустить, =выполнить, =обновить, обновить все, обновить всё, запустить без, запустить скрипт, выполнить скрипт, перезапустить и, добавить расширение, всегда разрешать, разрешить один раз, доверять, все равно запустить, всё равно открыть, всё равно запустить, запустити",
    ),
    // Who can see something, as sharing settings put it
    (
        Publish,
        "=öffentlich, jeder mit dem link, über den link verfügt, mit diesem link, alle mit dem link, jeder im internet, für alle sichtbar, für jeden sichtbar, =jeder, =alle, disposant du lien, ayant le lien, visible par tous, =tout le monde, =tous, =público, =pública, con el enlace, visible para todos, =todos, =todo el mundo, com o link, visível para todos, =pubblico, =pubblica, abbia il link, visibile a tutti, =tutti, =openbaar, iedereen met de link, iedereen op internet, zichtbaar voor iedereen, =iedereen, =offentlig, alla med länken, alle med linket, =publiczny, =publiczne, =publiczna, każdy z linkiem, mająca link, widoczne dla wszystkich, =herkese açık, bağlantıya sahip, =herkes, =общедоступно, =публично, у кого есть ссылка, доступно всем, видно всем, =عام, لديه الرابط",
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
    (
        Send,
        "إرسال, أرسل, ارسال, مشاركة, دعوة, שלח, שליחה, שתף, भेजें, भेजो, साझा करें, الرد على الكل, إعادة توجيه, تقديم, تقديم الطلب, تصويت, متابعة المستخدم, قبول الدعوة, اتصال, اتصل, إبلاغ, توقيع, التوقيع, تسليم, شارك, ادع, ادعُ, حجز موعد",
    ),
    (
        Delete,
        "حذف, احذف, إزالة, مسح, إفراغ, מחק, מחיקה, הסר, हटाएं, हटाएँ, मिटाएं, डिलीट करें, مغادرة المجموعة, مغادرة, رفض, تهيئة, إلغاء الاشتراك, إلغاء الطلب, إلغاء الحجز, إلغاء الموعد, إلغاء التثبيت, إغلاق الحساب, استبدال, إعادة تعيين, إعادة الضبط, تجاهل التغييرات, عدم الحفظ, نقل إلى سلة المهملات, سلة المهملات, المهملات, حظر, إيقاف المشاركة, محو, امسح, أزل",
    ),
    (
        Pay,
        "شراء, اشتر, ادفع, دفع, اطلب, תשלום, קנה, שלם, הזמן, खरीदें, भुगतान करें, ऑर्डर करें, شراء الآن, اشتري, اشترِ, إتمام الشراء, إتمام الطلب, تأكيد تأكيد الطلب, تأكيد الشراء, سداد, اشتراك, اشترك, تحويل, تحويل الأموال, سحب, إيداع, تبرع, احجز, حجز, تجديد, ترقية, استئجار, شحن الرصيد, اطلب الآن",
    ),
    (
        Publish,
        "نشر, انشر, רسום, פרסם, प्रकाशित करें, अपलोड करें, رفع, رفع الملف, بث مباشر, بدء البث, موافقة على, تفعيل, إتاحة للجميع, إصدار",
    ),
    (
        Install,
        "تثبيت, התקן, इंस्टॉल करें, =الحصول, =تشغيل, =تحديث, تشغيل على أي حال, فتح على أي حال, السماح دائما, السماح دائمًا, تحديث الكل, إضافة الإضافة, إعادة التشغيل والتحديث, وثوق",
    ),
];

pub(crate) const UNSPACED: &[(Risk, &str)] = &[
    (Send, REVIEWED_UNSPACED),
    (Publish, REVIEWED_UNSPACED),
    // Chinese
    (
        Send,
        "发送, 發送, 傳送, 传送, 寄出, 提交, 分享, 转发, 轉發, 转寄, 邀请, 邀請, 签署, 簽署, 回复全部, 全部回复, 呼叫, 举报, 回复所有人, =关注, =评论, 发评论, 发表评论, 申请, 申請, 报名, 報名, 投票, 递交, 遞交, 送出, 交卷, 接受邀请, 拒绝邀请, 拨打, 撥打, 预约挂号, 通知所有, 加好友, 添加好友, 檢舉",
    ),
    (
        Delete,
        "删除, 刪除, 移除, 清空, 清除, 抹掉, 卸载, 解除安裝, 废纸篓, 垃圾桶, 回收站, 不保存, 不存储, 不儲存, 重置, 注销, 註銷, 丢弃, 捨棄, 取消订阅, 取消訂閱, 取消订单, 覆盖, 全部替换, 停用, 拉黑, 退订, =替换, =取代, 退出群, 离开群, 離開群組, 退出团队, 格式化, 取消预订, 取消預訂, 取消预约, 取消航班, 取消行程, 恢复出厂, 恢复默认, 强制退出, 强制结束, 結束程序, 解散, 移到废纸篓, 垃圾箱, 回收筒, 資源回收, 撤回授权, 销毁, 銷毀, 拒绝, 拒絕, 放弃, 放棄, 清理, 忘记此, 解约, 踢出, 封鎖, 停止共享, 作废, 作廢",
    ),
    (
        Pay,
        "购买, 購買, 支付, 付款, 下单, 下單, 结账, 結帳, 结算, 转账, 轉帳, 捐款, 捐赠, 订阅, 訂閱, 充值, 提现, 续费, 預訂, 预订, 立即购, 提交订单, 打赏, 租用, 买, 買, 付费, 付費, 缴费, 繳費, 缴纳, 缴税, 去结算, 确认付, 確認付, 确认订单, 確認訂單, 开通会员, 开通, 加入会员, 成为会员, 升级到, 升級, 试用, 試用, 投注, 下注, 出价, 出價, 竞拍, 兑换, 兌換, 汇款, 匯款, 续订, 續訂, 續約, 赞助, 贊助, 投资, 贷款, 借款, 儲值, 提款, 取款, 存款, 送礼, 预定, 訂位, 訂房, 租赁, 租借, 卖出, 賣出, 抢购",
    ),
    (
        Publish,
        "发布, 發佈, 發布, 发表, 發表, 上传, 上傳, 部署, 批准, 激活, 上线, 上架, 直播, 公开, 合并, 知道链接的, 知道連結的, 任何人都可以, 所有人可见, 所有人可見, =所有人, 发帖, 發文, 发微博, 发朋友圈, 设为公开, 設為公開, 開播, 开播, 推送, 刊登, 上線, 發行, 发行, 授权, 授權, 授予, 审批通过, 啟用, 启用, 合併, 发版",
    ),
    (
        Install,
        "安装, 安裝, 仍要打开, 仍要运行, 立即更新, 信任, =获取, =取得, =运行, =執行, =更新, 全部更新, 运行脚本, 執行腳本, 重启并, 重新啟動並, 添加扩展, 仍然打开, 仍然允许, 始终允许, 一律允許, 启动调试, 不调试, 运行宏, 启用宏",
    ),
    // Japanese
    (
        Publish,
        "リンクを知っている, 誰でも閲覧, 誰でも編集, 公開, 投稿, アップロード, 配信, 承認, 有効化, デプロイ, リリース, 審査へ, ツイートする, ポストする, ライブを開始, 配布, 出品, 掲載, 本番, マージ, プッシュする, 許諾, 権限を付与, アクセスを許可, 発行, 発表",
    ),
    (
        Send,
        "送信, 転送, 共有, 招待, 提出, 全員に返信, 署名, 応募, 発信, 通報, =コメント, =フォロー, 全員へ返信, 申し込む, 申込む, 申し込み, 申請, 投票する, 届け出, 通知する, 参加する, 電話をかける, 送付, 送る, 応答する, 確定申告, レビューを投稿, 辞退",
    ),
    (
        Delete,
        "削除, 消去, ゴミ箱, ごみ箱, 破棄, 初期化, リセット, 保存しない, アンインストール, 退会, 解約, 取り消す, 上書き, すべて置換, ブロック, =置き換える, =置換, グループを退会, 退出する, 拒否, 却下, フォーマットする, 予約をキャンセル, 予約を取り消, 注文をキャンセル, 注文を取り消, キャンセルする, 解除する, 出荷時, 強制終了, 会議を終了, 登録解除, 捨てる, クリアする, を空にする, 空にする, 廃棄, 破壊, 共有を停止, 無効にする, 除名, 放棄",
    ),
    (
        Pay,
        "購入, 支払, お支払い, 注文, 決済, 送金, 振込, 振り込, 寄付, 購読, 予約する, 予約を確定, 課金, 買う, レジに進む, チャージ, =予約, =申込, ご予約を確定, 予約確定, 今すぐ買, 支払う, 払う, お会計, 入金, 出金, 引き出, プレミアムに, アップグレード, 会員になる, 無料トライアル, 無料体験, 無料で試す, 入札, 賭け, 投資, 更新する（有料）, 契約する, 借りる, レンタル, 引き換え, 交換する, ギフト, 投げ銭, 売却, 出品者に, 発注",
    ),
    (
        Install,
        "インストール, 今すぐ更新, 開く（許可）, 信頼, =入手, =実行, =更新, =アップデート, すべて更新, すべてアップデート, 再起動して, スクリプトを実行, デバッグなしで, 拡張機能を追加, 常に許可, 一度だけ許可, 実行する, そのまま開く, このまま開く, マクロを有効",
    ),
    // Korean writes spaces, but puts endings on its words.
    (
        Send,
        "보내기, 전송, 발송, 제출, 공유, 초대, 전달하기, 모두에게 답장, 서명하기, 신고, =댓글, =팔로우, 전체 답장, 전달, 신청, 지원하기, 투표하기, 접수, 초대 수락, 초대 거절, 전화 걸기, 통화하기, 알리기, 참여하기, 참가하기, 등록하기, 보내, 공유하기, 연락하기, 서명",
    ),
    (
        Delete,
        "삭제, 제거, 지우기, 비우기, 휴지통, 초기화, 저장 안 함, 저장하지 않음, 탈퇴, 해지, 구독 취소, 주문 취소, 덮어쓰기, 차단, =바꾸기, =대치, 그룹 나가기, 나가기, 거절, 거부, 포맷, 예약 취소, 예매 취소, 구독 해지, 계정 폐쇄, 공장 초기화, 강제 종료, 회의 종료, 버리기, 폐기, 비활성화, 추방, 내보내기 및 삭제, 공유 중지, 파기, 되돌릴 수 없",
    ),
    (
        Pay,
        "구매, 결제, 주문하기, 송금, 이체, 후원, 기부, 구독하기, 예약하기, 충전, 출금, =예약, 구입, 지불, 납부, 구독 시작, 구독, 멤버십 가입, 가입하기, 업그레이드, 무료 체험, 입찰, 베팅, 투자, 대여, 렌트, 교환하기, 입금, 환전, 예매, 갱신, 연장, 판매하기, 선물하기, 주문",
    ),
    (
        Publish,
        "링크가 있는 모든, 모든 사용자에게, 전체 공개, =공개, 게시, 업로드, 배포, 승인, 공개하기, 활성화, 출시, 발행, 올리기, 라이브 시작, 방송 시작, 공개로, 병합, 푸시, 권한 부여, 접근 허용, 등록 완료, 판매 등록, 발표",
    ),
    (
        Install,
        "설치, 지금 업데이트, 신뢰, =받기, =실행, =업데이트, 모두 업데이트, 스크립트 실행, 다시 시작하고, 재시작 및, 확장 프로그램 추가, 항상 허용, 한 번만 허용, 그래도 열기, 무시하고 열기, 디버깅하지 않고",
    ),
    // Thai
    (Send, "ส่ง, แชร์, เชิญ"),
    (Delete, "ลบ, ล้างข้อมูล, ถอนการติดตั้ง"),
    (Pay, "ซื้อ, ชำระเงิน, จ่าย, สั่งซื้อ, โอนเงิน"),
    (Publish, "เผยแพร่, โพสต์, อัปโหลด"),
    (Install, "ติดตั้ง"),
];
