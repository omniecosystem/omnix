# Model for the Core quickstarts

The Windows and Android CPU text examples were qualified with
[`gemma-4-E2B-it.litertlm`](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/2e12bfd869b2962984f97a1f2a26807316d534cc/gemma-4-E2B-it.litertlm)
from the LiteRT Community. The file is 2,588,147,712 bytes. Review its license
and download it once. To verify the download in PowerShell:

```powershell
$model = 'C:\models\gemma-4-E2B-it.litertlm'
$expected = '181938105e0eefd105961417e8da75903eacda102c4fce9ce90f50b97139a63c'
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $model).Hash -ne $expected) {
    throw 'Model checksum mismatch.'
}
```

On Windows, pass the verified file’s absolute path to the example. For Android,
copy the file to your device and select it in the sample app. The SDK and
samples fetch the runtime separately from the model.
