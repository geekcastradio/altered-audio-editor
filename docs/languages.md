# The interface in other languages

The Rust interface can be shown in another language. No language comes with the program yet: this is the way in for the first ones.

## How it works

- The English words are the key. What is about to be drawn is looked up in the language's list, and what is not in the list shows in English. A half finished list is fine to try.
- `{}` stands for a number or a name that changes, such as `Remove Checked ({})`. The translation has the same number of `{}`, in the same order. A phrase whose places do not match shows in English.
- Three dots or a colon after a label are left out of the list and put back by the program.
- Names of clips and files are never translated. A track that is called exactly like a word of the interface may be; that is known and will be looked at when a first language is in use.
- Nothing is fetched. A list is a file on the computer.

## Making one

1. `node scripts/language-list.mjs es` writes `languages/es.json` with every phrase and an empty translation (use the code of your language).
2. Fill in what you can.
3. To try it, copy the file to a folder called `languages` in the program's settings folder, and add `"app.language": "es"` to the saved preferences.
4. Run the script again after an update: it adds what is new and keeps what is done.

The list also catches some words that are never shown. Leave those empty.

## Not done

- A choice of language in Settings. It comes with the first language.
- Letters outside the Latin alphabet: the program's fonts do not have them.
- The User Guide.
