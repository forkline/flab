import { panel } from '@forkline/flab-tool/panel'
import '@forkline/flab-tool/base.css'

/** What Flab writes for a panel. Vite builds this one, so that it works with the sample data too. */
panel({
  title: 'Cost by factory',
  inputs: { product: 'flab/product' },
  query: {
    from: 'flab/run',
    where: { product: '{product}' },
    group: 'factory',
    measure: { sum: 'cost' },
  },
  show: { bars: { format: 'money' } },
})
