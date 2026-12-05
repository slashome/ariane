import { useState } from 'react'
import { useAddPersona, useAddRight, useAddRole, useChangePersona, useChangeRight, useChangeRole } from '../api/use-vocabulary'
import { isVocabularyId, type VocabularyKind } from '../model/vocabulary'
import { Button, Dialog, Input, NativeSelect } from '@/shared/ui'

export interface EditedEntry {
  id: string
  name: string
  description?: string
  role?: string | null
  rights?: string[]
  renames: string
}

export interface EntryOption {
  id: string
  name: string
}

const nouns: Record<VocabularyKind, string> = { role: 'role', persona: 'persona', right: 'right' }

const idHints: Record<VocabularyKind, { placeholder: string; text: string }> = {
  role: { placeholder: 'member', text: 'What stories write in roles, such as member or hermes:admin.' },
  persona: { placeholder: 'penelope', text: 'What stories write in personas, such as penelope or user:rh.' },
  right: { placeholder: 'lists:share', text: 'What roles write in rights, such as share or hermes:admin.' },
}

const descriptionHints: Record<VocabularyKind, string> = {
  role: 'Who acts in this role, in Markdown. Optional.',
  persona: 'Who they are and what they want, in Markdown. Optional.',
  right: 'What the right allows, in Markdown. Optional.',
}

function useSave(kind: VocabularyKind) {
  const addRole = useAddRole()
  const changeRole = useChangeRole()
  const addPersona = useAddPersona()
  const changePersona = useChangePersona()
  const addRight = useAddRight()
  const changeRight = useChangeRight()
  const add = { role: addRole, persona: addPersona, right: addRight }[kind]
  const change = { role: changeRole, persona: changePersona, right: changeRight }[kind]
  return { add, change, pending: add.isPending || change.isPending }
}

export function EntryDialog({
  kind,
  node,
  entry,
  options,
  onClose,
}: {
  kind: VocabularyKind
  node: string
  entry: EditedEntry | null
  options: EntryOption[]
  onClose: () => void
}) {
  const { add, change, pending } = useSave(kind)
  const [name, setName] = useState(entry?.name ?? '')
  const [id, setId] = useState(entry?.id ?? '')
  const [description, setDescription] = useState(entry?.description ?? '')
  const [role, setRole] = useState(entry?.role ?? '')
  const [rights, setRights] = useState<string[]>(entry?.rights ?? [])
  const noun = nouns[kind]
  const valid = name.trim() !== '' && isVocabularyId(id) && (kind !== 'persona' || role !== '')

  const sameRights = (left: string[], right: string[]) => left.length === right.length && left.every((value, index) => value === right[index])

  const save = () => {
    if (!valid) {
      return
    }
    const done = { onSuccess: onClose }
    const extra = kind === 'persona' ? { role } : kind === 'role' ? { rights } : {}
    if (entry === null) {
      add.mutate({ node, id, name: name.trim(), description: description.trim() === '' ? undefined : description, ...extra }, done)
      return
    }
    const changedExtra =
      kind === 'persona' && role !== entry.role ? { role } : kind === 'role' && !sameRights(rights, entry.rights ?? []) ? { rights } : {}
    change.mutate(
      {
        node,
        id: entry.id,
        name: name.trim(),
        description: description.trim() !== (entry.description ?? '').trim() ? description : undefined,
        rename_to: id !== entry.id ? id : undefined,
        ...changedExtra,
      },
      done,
    )
  }

  const toggleRight = (right: string, checked: boolean) =>
    setRights((current) => (checked ? [...current, right] : current.filter((value) => value !== right)))

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={entry === null ? `Add a ${noun}` : `Edit ${entry.name}`}
      description={`Declared in ${node === '' ? '(home)' : node}, for every story below it.`}
      className="w-[32rem]"
    >
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault()
          save()
        }}
      >
        <label className="space-y-1 text-sm">
          <span className="font-medium">Name</span>
          <Input value={name} onChange={(event) => setName(event.target.value)} autoFocus />
        </label>
        <label className="space-y-1 text-sm">
          <span className="font-medium">Id</span>
          <Input
            value={id}
            className="font-mono"
            placeholder={idHints[kind].placeholder}
            aria-invalid={id !== '' && !isVocabularyId(id)}
            onChange={(event) => setId(event.target.value)}
          />
          <span className="block text-xs text-muted-foreground">
            {idHints[kind].text} An optional group comes first, before a colon.
            {entry !== null && id !== entry.id && ` Renaming rewrites ${entry.renames}.`}
          </span>
        </label>
        {kind === 'persona' && (
          <label className="space-y-1 text-sm">
            <span className="font-medium">Role</span>
            <NativeSelect value={role} onChange={(event) => setRole(event.target.value)} aria-invalid={role === ''}>
              <option value="" disabled>
                Choose a role
              </option>
              {options.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.name} ({option.id})
                </option>
              ))}
            </NativeSelect>
            <span className="block text-xs text-muted-foreground">The role the persona acts in; a story naming the persona names this role too.</span>
          </label>
        )}
        {kind === 'role' && (
          <fieldset className="space-y-1 text-sm">
            <legend className="font-medium">Rights</legend>
            {options.length === 0 ? (
              <p className="text-xs text-muted-foreground">No right is declared yet: add rights first, then give them to the role.</p>
            ) : (
              <div className="flex flex-wrap gap-x-4 gap-y-1">
                {options.map((option) => (
                  <label key={option.id} className="flex items-center gap-1.5">
                    <input type="checkbox" checked={rights.includes(option.id)} onChange={(event) => toggleRight(option.id, event.target.checked)} />
                    {option.name}
                  </label>
                ))}
              </div>
            )}
          </fieldset>
        )}
        <label className="space-y-1 text-sm">
          <span className="font-medium">Description</span>
          <textarea
            value={description}
            rows={4}
            onChange={(event) => setDescription(event.target.value)}
            className="w-full rounded-md border border-border bg-background p-2 font-mono text-sm focus-visible:outline-2 focus-visible:outline-ring"
          />
          <span className="block text-xs text-muted-foreground">{descriptionHints[kind]}</span>
        </label>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" disabled={!valid || pending}>
            {entry === null ? 'Add' : 'Save'}
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
