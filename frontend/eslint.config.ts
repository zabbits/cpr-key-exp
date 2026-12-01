import antfu from '@antfu/eslint-config'

export default antfu(
  {
    type: 'app',
    ignores: ['**/dist/**', '**/pnpm-workspace.yaml'],
    formatters: {
      css: true,
      html: true,
      markdown: 'prettier',
    },
    stylistic: {
      indent: 2,
      quotes: 'single',
    },
    typescript: true,
    vue: {
      a11y: true,
    },
  },
  {
    files: ['**/*.vue'],
    rules: {
      'vue/html-closing-bracket-newline': [
        'error',
        {
          singleline: 'never',
          multiline: 'always',
        },
      ],
      'vue/multiline-html-element-content-newline': [
        'error',
        {
          ignores: ['pre', 'textarea'],
          ignoreWhenEmpty: true,
          allowEmptyLines: false,
        },
      ],
      'vue/mustache-interpolation-spacing': ['error', 'always'],
    },
  },
)
