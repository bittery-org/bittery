# Design

What somebody has to know who builds a page, as far as the code does not say it. The look comes from a
prototype that the maintainer chose. Copy from the list of Items and the open Item, they are complete:
`packages/app/src/items`.

## Where things live

| | |
|---|---|
| `packages/ui/src/tokens.css` | Every colour, size, radius, shadow and duration. The names say what something is for. |
| `packages/ui` | Building blocks. They know nothing about Vaults, Accounts or the Runtime. |
| `packages/app` | The pages, for Web and Desktop. |
| `apps/web`, `apps/desktop` | The start, the routes, and what only that platform has. |

The pages before the app are in `packages/app/src/outside`: unlock, sign-in, sign-up, Invitation, recovery
and the last step with the Emergency Kit. The kit itself is in `packages/app/src/kit`: the sheet, its file
and its code, and what reads them again. `packages/app/src/shared-link` is the page of a share link. It starts no Runtime and
stays small, so it imports nothing that does.

The settings are in `packages/app/src/settings`, one file for each row. A new one is a `SettingRow` with its
card, or a `SettingLine` if all its possibilities stand beside each other.

A page is a component in `packages/app` and a route file in each app that shows it. It gets the
Items, Vaults and tags from `useItems()`, actions from `useItemActions()`, and what differs between Web and
Desktop from `usePlatform()`. Pages link with the TanStack `Link` and the paths that both apps share.

## Look

- **Quiet, one thing at a time.** One main button in sight. Purple is for that button, the focus and the
  logo, never for a surface that only has to look nice.
- **Dark and light have the same value.** Look at both, always, also on the phone.
- **Paper and ground.** Rows lie on the ground in the dark, and on a white paper in the light. `Paper` and
  `LongPaper` do that. Do not put cards on cards.
- **Lines, not boxes.** A line begins below the word, not below the picture, and leaves with the row that
  somebody points at.
- **Weight says what matters**, not size. Names are 500, everything beside them is quieter in colour.
- **Colours of Vaults and tags** stand only in their sign or dot, never behind words.
- **A sheet of paper is white in the dark too**, like the Emergency Kit or a shared Item. `light` around it
  gives everything inside the light values.
- Never write a colour, a shadow or a duration into a component. If a token is missing, say so first.

## The browser extension

It has the building blocks of `packages/ui` and values of its own. All of them stand in
`apps/extension/src/look/look.css`, once for the small window, for the list and the cards on a website and for
the questions. A little lighter in the dark, because it lies in the frame of the browser and on other pages.

- **Ground and surface.** Where something lies on it, the window is `ground`. Where a question fills it, like a
  passkey, a server or the locked page, it is `asking`, the surface itself.
- **One row** (`look/row.tsx`): 56 px, a picture, two lines, one thing at the end. The sign for Enter stands only
  where Enter takes this row. A login of the website itself has its Vault as its picture, because the website is
  the same for all of them.
- **One question** on a website (`list/question.tsx`), always equally high: the page sees how high it is.
- **Purple** is the one main button, the field somebody writes in, a switch that is on and the logo. The search
  always has the focus, so its ring is quiet.
- **On a website** the list and the cards are as light or dark as what lies around them (`lib/ground.ts`). That is
  decided once, when they open. What is not clear follows the setting of Bittery. The windows always do.
- **The small window is round** inside the frame of the browser. The corners have the colour of that frame, and
  `prefers-color-scheme` says there whether the browser is light or dark.
- No style sheet comes into the page of a website. The values for the frame and for the sign in a field stand in
  `look/guest.ts`.

## Behaviour

- **What has a row opens in its row** (`CardList`, `Row`). A dialog is only for what has no row yet, a
  question only before something that nobody can undo. `Row` has three looks: a `line`, a `tall` one with
  the detail below the name, and the `person` whose page it is.
- **What is open stands in the address** (`useOpenCard`), so the back button of the browser closes it. A card
  that shows one thing after the other tells its `CardList` with `view`.
- **The open card turns** to its form, to sharing and to its links (`CardView`), and back to the Item. A form
  is a list of `Field` lines, with the words in the same column as in the open Item. `FieldGroup` is for a
  line with several controls.
- **Nothing that somebody wrote is lost without a question.** `useLoss` says what would be lost, and
  whatever leads away goes through `useLeave`. The back button and a reload ask as well.
- **What can be undone needs no question.** Do it, say it (`useToast`) and offer the way back. A message
  belongs to its Account and goes when that is locked or left.
- **While something is saved nobody changes it** (`Still`), and what somebody writes about an Item lives above
  the list, because a row can go at any time.
- **No name in an address.** It reaches the Server with a reload and stays in the history. An id says nothing.
- **Escape, back, the X and a click beside** do the same. Only the top layer closes. What opens above the
  page carries `data-layer`, so that the layers below it know.
- **A place to choose works with 60 Vaults**: `Chooser` and `ManyChooser`, not a menu. Up to eight options
  it shows no search field, unless it lies over a card on a website (`isOver`).
- **Before the app** there is one question on a page (`OutsidePage`), its field is high (`isTall`), and the
  back button of the browser leads one step back (`useStep`).
- **1,500 Items**: `LongPaper` draws what is near the window. Look at every Item once, where they come in
  (`ItemsProvider`), and not on each key press.
- **Nothing jumps.** What changes its weight has the room for the bold word from the start, and numbers
  are `tabular-nums`. A row that was just used or changed keeps its place until somebody comes back to the
  list (`useArrival`).
- **Movement** says where something comes from and takes 280 ms at most. `prefers-reduced-motion` is
  handled once in `tokens.css`; a script asks `matches("calm")`.
- **Secrets** stay hidden until somebody asks, are shown in Geist Mono (`Secret`) and are hidden again when
  the card closes. No list shows what is in a secure note, and none a door code: `hideNumbers`. Master
  password, Secret Key and Recovery Key stay in the step that asks for them. A request that takes one goes
  through `useAttempt`, because a mutation keeps its input.

## Widths

`phone` up to 704 px, `columns` from 800 px, `shelf` from 1180 px; `low` is a low window. The smallest
Desktop window is 850 px wide. On the phone a target is at least 44 px high (`finger`, if it looks lower), fields have 16 px letters, and
menus come from below.

## Words

Short sentences that say what to do. The vocabulary is in `CONTEXT.md`. Every text stands in `en.json` and
`de.json`; German is longer, so look at it on the phone.

## Access

Everything works with the keyboard, in the order in which it is read. A sign without a word has a label that
names its object: "Copy password: GitHub". Text has a contrast of at least 4.5 to 1, also the quiet one.
What changes without a click is said with `announce`.
