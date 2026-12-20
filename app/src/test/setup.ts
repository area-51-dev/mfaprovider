import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach } from 'vitest'

// A shared CI runner can be several times slower than a developer machine; the default one
// second of waiting for the screen to catch up made correct tests fail there.
configure({ asyncUtilTimeout: 5000 })

afterEach(cleanup)
