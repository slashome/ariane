import { cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { ApiError, type Dependent, type DropAnswers } from '@/shared/api'
import { useDropQuestion } from './drop-question'

function dependent(reference: string, dependsOn: string, inheritedBy: string[] = []): Dependent {
  return { reference, title: `Title of ${reference}`, status: 'todo', depends_on: dependsOn, inherited_by: inheritedBy }
}

function refusal(dependents: Dependent[]) {
  return new ApiError('/api/items', 422, { error: 'dropping it leaves dependents without an answer', dependents })
}

function Harness({ send }: { send: (answers: DropAnswers | undefined) => Promise<unknown> }) {
  const question = useDropQuestion()
  return (
    <>
      <button type="button" onClick={() => question.run(send)}>
        Drop T1
      </button>
      {question.dialog}
    </>
  )
}

afterEach(cleanup)

describe('useDropQuestion', () => {
  it('sends at once and asks nothing when the drop has no dependents', async () => {
    const send = vi.fn(async () => ({}))
    render(<Harness send={send} />)
    await userEvent.click(screen.getByRole('button', { name: 'Drop T1' }))
    expect(send).toHaveBeenCalledWith(undefined)
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('asks about each dependent, applies a choice to all, and asks again about the dependents of a dependent dropped too', async () => {
    const send = vi
      .fn<(answers: DropAnswers | undefined) => Promise<unknown>>()
      .mockRejectedValueOnce(refusal([dependent('p#T2', 'p#T1'), dependent('p#S1', 'p#T1', ['p#T5'])]))
      .mockRejectedValueOnce(refusal([dependent('p#T3', 'p#T2')]))
      .mockResolvedValueOnce({})
    render(<Harness send={send} />)
    await userEvent.click(screen.getByRole('button', { name: 'Drop T1' }))

    const dialog = await screen.findByRole('dialog', { name: 'Drop it with 2 dependents?' })
    expect(dialog).toHaveTextContent('and so does the work under it: p#T5')
    const confirm = screen.getByRole('button', { name: 'Drop' })
    expect(confirm).toBeDisabled()
    await userEvent.click(within(screen.getByRole('radiogroup', { name: 'Apply to all' })).getByText('Keep it waiting'))
    await userEvent.click(within(screen.getByRole('radiogroup', { name: 'What becomes of p#T2' })).getByText('Drop it too'))
    await userEvent.click(confirm)
    expect(send).toHaveBeenLastCalledWith({ each: { 'p#T2': 'drop', 'p#S1': 'keep' } })

    await screen.findByRole('dialog', { name: 'Drop it with a dependent?' })
    await userEvent.click(within(screen.getByRole('radiogroup', { name: 'What becomes of p#T3' })).getByText('Remove the dependency'))
    await userEvent.click(screen.getByRole('button', { name: 'Drop' }))
    expect(send).toHaveBeenLastCalledWith({ each: { 'p#T2': 'drop', 'p#S1': 'keep', 'p#T3': 'remove' } })
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(send).toHaveBeenCalledTimes(3)
  })

  it('writes nothing more when the question is cancelled', async () => {
    const send = vi.fn<(answers: DropAnswers | undefined) => Promise<unknown>>().mockRejectedValueOnce(refusal([dependent('p#T2', 'p#T1')]))
    render(<Harness send={send} />)
    await userEvent.click(screen.getByRole('button', { name: 'Drop T1' }))
    await screen.findByRole('dialog')
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(send).toHaveBeenCalledTimes(1)
  })
})
