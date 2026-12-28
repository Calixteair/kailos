## Messages de la ligne de commande kailos.

cli-usage =
    Utilisation : kailos --version
                  kailos msg <id> [-a nom=valeur]... [--lang en|fr]
cli-error-argument-syntax = Argument invalide : -a attend nom=valeur.
cli-error-argument-value = Valeur invalide pour { $name } : les caractères de contrôle et de format sont interdits.
cli-error-id-not-found = Le message { $id } n'est défini dans aucune langue.
cli-error-locale = Les fichiers de messages de { $path } sont illisibles ou invalides.
cli-warn-argument-missing = Le message { $id } attend l'argument { $name }.
cli-error-locale-unreadable = Impossible de lire { $path } : { $reason }.
cli-error-locale-syntax = { $path }, ligne { $line } : erreur de syntaxe.
cli-error-locale-duplicate = { $path } : le message { $id } est défini deux fois.
cli-error-locale-too-large = { $path } : le fichier dépasse 1 Mio.
cli-error-locale-not-plain = { $path } : le message live { $id } ne peut utiliser que des variables simples.
cli-error-locale-tab = { $path } : le message live { $id } contient une tabulation.
cli-error-message-invisible = Le message { $id } produit des caractères de contrôle ou de format.
cli-warn-message-error = Le message { $id } ne se résout pas proprement : { $reason }.
