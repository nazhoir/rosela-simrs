# UI components

The web app, the desktop app (the same web build) and the kiosk use the components of
`packages/ui`, which come from [shadcn-svelte](https://shadcn-svelte.com) (style "nova", on
bits-ui). Pages do not draw their own buttons, inputs, tables or dialogs.

## Where things are

- `packages/ui/src/components/ui/<name>/`: the shadcn-svelte components, copied in by its CLI
  (MIT licence, see `NOTICE`). They are ours to adapt; the changes are listed below.
- `packages/ui/src/components/*.svelte`: the forms of this app built from them: `Card` (title,
  description, actions), `Field` (label, control, hint or error), `Dialog` (a form in a modal),
  `DataTable` (header row and empty state), and `Button`, `Input`, `Select`, `Textarea`, `Alert`
  and `Badge` with the props the pages use (`loading`, `invalid`, `tone`).
- `packages/ui/src/index.ts` exports both: the forms by name (`Card`, `Field`, ...) and the
  shadcn-svelte parts as namespaces (`Table.Row`, `Tabs.Trigger`, `Sidebar.Menu`, ...).

Use the forms first, then the parts. A list of clickable rows is `Button` with
`variant="ghost"` (or `"outline"` for a bordered card) and `h-auto justify-stretch text-left
whitespace-normal`; an empty list is `Empty.Root` with `Empty.Description`; a hidden detail is
`Collapsible`; a switch between views of a page is `Tabs`.

## Adding a component

```sh
cd packages/ui
bunx shadcn-svelte@latest add <name>
bun run after-add
```

`after-add` turns the CLI's `@rosela/ui/...` imports into relative ones (the apps import this
package's source, not a build) and gives each new file its MIT header. Then check the component
against the list below and run `bun run check`.

## Local changes to the shadcn-svelte components

- Sizes for touch screens at counters and on kiosks: `Button` is 44 px high by default (`sm` 32 px,
  `lg` 48 px, `icon` 44 px), `Input` and `NativeSelect` 44 px.
- Text for people is Indonesian: "Tutup" for the close buttons of `Dialog` and `Sheet`, "Buka atau
  tutup menu" for the sidebar trigger and rail, the mobile sidebar's title and description.
- `Table.Cell` wraps long text (diagnoses, notes); the CLI's version does not.
- The `Dialog` overlay is hidden when printing.
- The state variants the components use (`data-active:`, `data-open:`, `data-checked:`,
  `data-horizontal:`, ...) are in `packages/ui/src/components/ui/variants.css`, copied from
  shadcn-svelte's own stylesheet. Tailwind has no such variants: without the file `data-active:`
  also matches `data-active="false"`, and `data-checked:` never matches `data-state="checked"`.
  When a new component brings a state that is not in the file, add it there.
- `Tabs.List` has a fixed height when it is horizontal. Tabs that wrap need
  `group-data-horizontal/tabs:h-auto`; a plain `h-auto` does not win over it.
- `Sidebar.MenuButton` renders its merged props without `{@const}`, which Svelte 5.63 deprecates.
- `@lucide/svelte` is held at 1.96: the 1.97.0 package on npm lacks the files its exports name.

## Tokens

Colours come from `packages/tokens` (`bun run gen:tokens` writes `theme.css`). Besides the
brand colours, it has the variables shadcn-svelte expects: `accent` (hover surfaces of menus and
ghost buttons), `popover` and the `sidebar-*` set. The soft green of success messages is
`success-soft` (`bg-success-soft text-success-soft-foreground`). The radius scale follows
shadcn-svelte from `--radius` (8 px): `rounded-lg` is 8 px, `rounded-xl` 12 px.
