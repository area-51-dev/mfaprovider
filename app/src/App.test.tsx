import { render, screen } from '@testing-library/react'
import { expect, it } from 'vitest'
import { ApiContext } from '@/ipc/api-context'
import { fakeApi } from '@/test/fake-api'
import { saveSeenVersion } from '@/features/whats-new/whats-new'
import { App } from './App'

it('renders the app title and the unlock screen for an existing vault', async () => {
  // The what's-new dialog would cover the app and make it inert; this test is about the vault screen.
  saveSeenVersion('0.17.0')
  render(
    <ApiContext.Provider value={fakeApi()}>
      <App />
    </ApiContext.Provider>,
  )
  expect(screen.getByRole('heading', { name: 'MFA Provider' })).toBeInTheDocument()
  expect(await screen.findByRole('heading', { name: 'Unlock' })).toBeInTheDocument()
})
