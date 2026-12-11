# Burin's languages

*[En français](README.fr.md)*

Each file here holds Burin's interface in one language: `fr.po` is the French. No programming is
needed to correct one. English has no file: it is what the program is written in.

## Correcting a wording

Open the file in [Poedit](https://poedit.net), a free program, or in any text editor. Each text is
there twice, the English first and its wording under it:

```
msgid "Save"
msgstr "Enregistrer"
```

Change only what is between the quotes after `msgstr`. The English above is how the program finds
the text: changed, it is no longer found.

- **Blanks.** What is in braces, as `{}` or `{name}`, is where the program puts a number or a name.
  Keep every one of them. Those with a name may change places; those that are only `{}` stay in order.
- **One or several.** A text that changes with a number has a wording for each: `msgstr[0]` for one
  thing, `msgstr[1]` for several.
- **A word with two meanings** has a line `msgctxt` that says which one it is: "Drill" the tool, for
  one.
- `\n` starts a new line, and `\"` is a quote.
- A space at the start or the end, and dots at the end, are there for a reason: keep them.

A wording left empty shows in English, and one that is badly written never stops Burin.

## Adding a language

1. Make a copy of `fr.po` named for the language by its two letters: `de.po` for German. In Poedit,
   that is File > New From Existing PO File.
2. At its top, change `Language:`, and the `Plural-Forms:` line to your language's own.
   Poedit writes both by itself.
3. Replace the wordings. The comments that start with `#.` say which part of the program the texts
   under them are from. The words of the trade listed at the top are worth choosing first: they
   come back everywhere.
4. Add one line to [crates/burin-base/src/i18n/list.rs](../crates/burin-base/src/i18n/list.rs), under the French one: the two letters,
   the language's own name for itself, and the file. Burin then offers it in its preferences, and
   takes it by itself on a computer in that language.

Send the file, or a pull request. Burin's tests read every language here: they say which texts are
missing, twice there or no longer used, and which blanks were lost.
