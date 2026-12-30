# The interface in other languages

The Rust interface can be shown in another language. Spanish comes with the program, as a beta: it was made by machine on 2026-12-29 and no speaker has read it yet. The choice is in Settings > Appearance > Language.

## How it works

- The English words are the key. What is about to be drawn is looked up in the language's list, and what is not in the list shows in English. A half finished list is fine to try.
- `{}` stands for a number or a name that changes, such as `Remove Checked ({})`. The translation has the same number of `{}`, in the same order. A phrase whose places do not match shows in English.
- A place in the menus (`File > Open`), a button with its key (`Razor (R): ...`) and sentences one after another are put together from their parts, so the parts are all the list needs.
- Three dots, a colon or a full stop after a label are left out of the list and put back by the program.
- The lines of a paragraph in a dialog are one phrase, put together the same way by the script and by `native-ui/src/dialog_lang.rs`.
- Names of clips and files are never translated. A track that is called exactly like a word of the interface may be; that is known and will be looked at when a first language is in use.
- Nothing is fetched. A list is a file on the computer.

## Making one

1. `node scripts/language-list.mjs es` writes `languages/es.json` with every phrase and an empty translation (use the code of your language).
2. Fill in what you can.
3. To try it, copy the file to a folder called `languages` in the program's settings folder and pick it in Settings > Appearance > Language. A file there stands before the one that comes with the program, so a correction to Spanish can be tried the same way.
4. Run the script again after an update: it adds what is new and keeps what is done.

The list also catches some words that are never shown. Leave those empty. So are the replies to an AI assistant (MCP): those stay in English on purpose.

For Spanish a test (`native-ui/tests/spanish_all.rs`) paints every screen in both languages and fails when something still reads the same. Words that are the same in both are in `native-ui/tests/data/same-in-spanish.txt`.

## Not done

- The normal view: it stays in English, since it is leaving.
- A Spanish reader. The list was gone over a second time on 2026-12-29, but no speaker has read it.
- More languages. German, Russian and Portuguese are the likely next ones, and are made when somebody asks for one in the Issues (project lead, 2026-12-29). Brazilian Portuguese was asked for once before.
- Letters outside the Latin alphabet: the program's fonts do not have them.
- The User Guide.
