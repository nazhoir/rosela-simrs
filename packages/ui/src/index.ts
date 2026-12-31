// SPDX-License-Identifier: AGPL-3.0-or-later
// UI components for web, desktop and kiosk.
//
// ./components/ui holds the shadcn-svelte components, added with the
// shadcn-svelte CLI (`bunx shadcn-svelte@latest add <name>` in this
// package) and adapted to the tokens (sizes for touch screens, Indonesian
// labels): see docs/ui.md. The components in ./components compose them into
// the forms of this app (a card with a title, a field with its label and
// error, a dialog for a form, ...). Use these first, then the shadcn-svelte
// parts below; do not write raw buttons, inputs or tables.
export { default as Alert } from './components/alert.svelte';
export { default as Badge } from './components/badge.svelte';
export { default as Button } from './components/button.svelte';
export {
	buttonVariants,
	type ButtonSize,
	type ButtonVariant
} from './components/ui/button/index.js';
export { default as Card } from './components/card.svelte';
export { Checkbox } from './components/ui/checkbox/index.js';
export { default as DataTable } from './components/data-table.svelte';
export { default as Dialog } from './components/dialog.svelte';
export { default as Field } from './components/field.svelte';
export { FieldLegend, FieldSet } from './components/ui/field/index.js';
export { default as Input } from './components/input.svelte';
export { Label } from './components/ui/label/index.js';
export { default as Select } from './components/select.svelte';
export { default as Textarea } from './components/textarea.svelte';

// shadcn-svelte parts, as namespaces (`<Table.Row>`, `<Sidebar.Menu>`).
export * as Accordion from './components/ui/accordion/index.js';
export * as AlertDialog from './components/ui/alert-dialog/index.js';
export * as Avatar from './components/ui/avatar/index.js';
export * as ButtonGroup from './components/ui/button-group/index.js';
export * as Collapsible from './components/ui/collapsible/index.js';
export * as DropdownMenu from './components/ui/dropdown-menu/index.js';
export * as Empty from './components/ui/empty/index.js';
export * as Item from './components/ui/item/index.js';
export { Kbd } from './components/ui/kbd/index.js';
export { Progress } from './components/ui/progress/index.js';
export * as RadioGroup from './components/ui/radio-group/index.js';
export { ScrollArea } from './components/ui/scroll-area/index.js';
export { Separator } from './components/ui/separator/index.js';
export * as Sheet from './components/ui/sheet/index.js';
export * as Sidebar from './components/ui/sidebar/index.js';
export { Skeleton } from './components/ui/skeleton/index.js';
export { Spinner } from './components/ui/spinner/index.js';
export { Switch } from './components/ui/switch/index.js';
export * as Table from './components/ui/table/index.js';
export * as Tabs from './components/ui/tabs/index.js';
export * as ToggleGroup from './components/ui/toggle-group/index.js';
export * as Tooltip from './components/ui/tooltip/index.js';
export { cn } from './utils';
