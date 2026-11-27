import { Badge } from '@/shared/ui'

// A question's status read as a category would be (ADR-0031): `open` as `waiting`, `answered` as
// `done`, `dropped` as `dropped` — the same tones every other item's status badge uses.
const tones: Record<string, string> = {
  open: 'bg-violet-500/15 text-violet-700 dark:text-violet-300',
  answered: 'bg-green-500/15 text-green-700 dark:text-green-300',
  dropped: 'bg-muted text-muted-foreground line-through',
}

const labels: Record<string, string> = { open: 'Open', answered: 'Answered', dropped: 'Dropped' }

export function QuestionStatusBadge({ status }: { status: string | null }) {
  const tone = status === null ? 'border-dashed border-border text-muted-foreground' : tones[status] ?? tones.open
  return <Badge className={tone}>{status === null ? 'no status' : labels[status] ?? status}</Badge>
}
