import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'
import { mount } from 'svelte'
import RunViewer, { type RunViewerContract } from './RunViewer.svelte'

const flab = await connect<RunViewerContract>()
mount(RunViewer, { target: document.body, props: { flab } })
