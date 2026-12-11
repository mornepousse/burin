# Les langues de Burin

*[In English](README.md)*

Chaque fichier de ce dossier contient les textes de Burin dans une langue : `fr.po` pour le français.
Pas besoin de savoir programmer pour en corriger un. L'anglais n'a pas de fichier : c'est la langue
dans laquelle le programme est écrit.

## Corriger un texte

Ouvrez le fichier avec [Poedit](https://poedit.net), un programme gratuit, ou avec n'importe quel
éditeur de texte. Chaque texte y est deux fois, l'anglais d'abord, sa traduction dessous :

```
msgid "Save"
msgstr "Enregistrer"
```

Ne changez que ce qui est entre les guillemets après `msgstr`. L'anglais au-dessus sert au programme
à retrouver le texte : s'il change, il n'est plus trouvé.

- **Les trous.** Ce qui est entre accolades, comme `{}` ou `{name}`, est l'endroit où le programme met
  un nombre ou un nom. Gardez-les tous. Ceux qui ont un nom peuvent changer de place ; ceux qui sont
  seulement `{}` restent dans l'ordre.
- **Un ou plusieurs.** Un texte qui change avec un nombre a une traduction pour chaque cas :
  `msgstr[0]` pour une seule chose, `msgstr[1]` pour plusieurs.
- **Un mot à deux sens** a une ligne `msgctxt` qui dit lequel c'est : « Drill » l'outil, par exemple.
- `\n` passe à la ligne, et `\"` est un guillemet.
- Une espace au début ou à la fin, des points à la fin : ils ont une raison, gardez-les.

Un texte laissé vide s'affiche en anglais, et un texte mal écrit n'empêche jamais Burin de marcher.

## Ajouter une langue

1. Copiez `fr.po` sous un nom fait des deux lettres de la langue : `de.po` pour l'allemand. Dans
   Poedit : Fichier > Nouveau depuis un fichier PO existant.
2. En haut du fichier, changez `Language:`, et la ligne `Plural-Forms:` pour celle de votre langue.
   Poedit écrit les deux tout seul.
3. Remplacez les traductions. Les commentaires qui commencent par `#.` disent de quelle partie du
   programme viennent les textes qui suivent. Choisissez d'abord les mots du métier listés en haut :
   ils reviennent partout.
4. Ajoutez une ligne dans [crates/burin-base/src/i18n/list.rs](../crates/burin-base/src/i18n/list.rs), sous celle du français : les deux
   lettres, le nom de la langue dans cette langue, et le fichier. Burin la propose alors dans ses
   préférences, et la prend tout seul sur un ordinateur dans cette langue.

Envoyez le fichier, ou une « pull request ». Les tests de Burin lisent toutes les langues de ce dossier :
ils disent quels textes manquent, sont en double ou ne servent plus, et quels trous ont été perdus.
