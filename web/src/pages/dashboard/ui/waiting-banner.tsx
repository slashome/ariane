import { ArrowRight, CircleHelp } from 'lucide-react'
import { Link } from 'react-router'
import { Badge } from '@/shared/ui'
import { waitingQuestionsLink, type QuestionTally } from '../model/waiting-questions'

export function WaitingBanner({
  owner,
  anyOpen,
  tally,
  outside,
}: {
  owner: string | null
  anyOpen: boolean
  tally: QuestionTally
  outside: number
}) {
  if (owner === null) {
    return anyOpen ? (
      <p className="flex flex-wrap items-center gap-2 rounded-lg border border-violet-500/40 bg-violet-500/5 px-4 py-2 text-sm">
        <CircleHelp className="size-4 shrink-0 text-violet-700 dark:text-violet-300" aria-hidden />
        <span className="font-medium">Questions are waiting for an answer.</span>
        <span className="text-muted-foreground">
          Declare who you are to see yours: <code>ariane config set owner &lt;handle&gt;</code>
        </span>
      </p>
    ) : null
  }

  if (tally.waiting === 0) {
    return null
  }

  return (
    <Link
      to={waitingQuestionsLink(null)}
      className="flex flex-wrap items-center gap-2 rounded-lg border border-violet-500/50 bg-violet-500/10 px-4 py-2 text-sm font-medium text-violet-800 transition-colors hover:bg-violet-500/20 dark:text-violet-200"
    >
      <CircleHelp className="size-4 shrink-0" aria-hidden />
      <span>
        {tally.waiting} {tally.waiting === 1 ? 'question' : 'questions'} waiting for you
      </span>
      {tally.blocking > 0 && (
        <>
          <span aria-hidden>·</span>
          <Badge className="bg-red-500/15 font-semibold text-red-700 dark:text-red-300">{tally.blocking} blocking</Badge>
        </>
      )}
      {outside > 0 && (
        <span className="font-normal text-muted-foreground">— {outside} outside pinned nodes</span>
      )}
      <ArrowRight className="ml-auto size-4 shrink-0" aria-hidden />
    </Link>
  )
}
