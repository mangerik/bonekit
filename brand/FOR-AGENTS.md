# Read this first

This folder is not about the code. It is for anybody, a person or an AI agent, who makes something public about Bonekit: a post, a page, a film, a listing, an answer. It holds the logo, the words, the facts, and the rules of what may be said. Pictures of the product, headers for the networks, templates and the scripts are in the whole kit: <https://bonekit.com/brand/>. Work from what is here, not from memory.

## Before anything goes out

1. **Is it open yet?** Look at <https://bonekit.com/releases/> and <https://github.com/mangerik/bonekit/releases>. The kit describes Bonekit from its opening on. If one of the two does not answer or says something else, stop and ask.
2. **Nothing is posted, sent or uploaded without the word of the owner of Bonekit.** Make it, show it, wait.
3. **Every sentence in this kit is approved.** One that is not in it is not: show it first.

## Where things are

| You need | Look in |
|---|---|
| All of it as data | `kit.json`: rules, words, facts, prices, systems, colours, and every file with its size, purpose and credit |
| What may be said and what may not | `words/RULES.md` |
| A sentence, a tagline, a description, the press paragraph | `words/WORDS.md`, or as plain text `words/plain/` |
| A fact, a price, an address, a number | `words/FACTS.md`, each with its source |
| The logo, its colours and letters | `README.md`; what others may do with it: `../TRADEMARK.md` |

## How to write a text

1. Take an approved sentence before you write one. Most posts need no new sentence.
2. The product is the subject: the editor, a drawing that becomes a character, an agent at work. The example characters are the proof, not the subject. The cat is a guest.
3. A new sentence says only what `words/FACTS.md` says. If the fact is not there, it is not said. Look at the source beside it when the kit is older than a month.
4. English and Indonesian say the same, with the same numbers. Write each as somebody of that language would, not word by word. Indonesian says "kamu".
5. Run `node make/say.mjs post.txt`. It needs nothing but Node, and it finds words that break a rule. It does not know whether a sentence is true: that stays with you.
6. Show a new sentence to the owner, English beside Indonesian, before it goes anywhere.

## The rules that are broken most easily

- The files for Windows, and for Macs with Intel chips, are an **alpha**. One person has opened the editor on a real computer with Windows 10; nobody has tried them on a real Mac with an Intel chip. Whoever names them says "alpha" in the same text.
- Pixel art and Unity are ideas. **Never** a promise.
- There is **no free trial**. Bonekit is free, Bonekit AI is paid. No price but the ones in `kit.json`.
- Oren, Kirana, Gupala, Jalak and Naga carry the credit **Bonekit example characters by mangerik, CC BY 4.0**. Whatever shows Gupala, the stone guardian, names him.
- Momo, the small dragon, and Ketupat may be shown in pictures and films of the ready-made movements. They are **not** example characters, have no open licence and carry no credit line. Momo is not the mascot of Bonekit: that is the grey cat.
- The logos of other makers never go into a picture of Bonekit.
- A number goes with how it was measured.

## The logo in a picture

Never generate it with an image model, nor any picture that carries it. The mark is one path, in `svg/`. Place that file, on black, in white, and leave the rest quiet.
