from requests import Response
import applicationProperties as appProp
from TranscryptService import TranscryptService
import base64
import json


def isNewVersionReleased(latestVersion):
    currentVersion = appProp.VERSION
    currentVersion = list(map(int, currentVersion.split('.')))
    latestVersion = list(map(int, latestVersion.split('.')))

    if currentVersion < latestVersion:
        return True
    return False


def encryptRequest(requestObject: str):
    privKey, iv = TranscryptService.generateAES()
    encryptedData = TranscryptService.AESEncrypt(privKey, iv, requestObject)
    encryptedKey = TranscryptService.RSAEncryptBytes(privKey)
    encryptedIv = TranscryptService.RSAEncryptBytes(iv)

    requestObject = {
        'data': encryptedData,
        'privateKey': encryptedKey,
        'iv': encryptedIv,
    }
    return requestObject


def decryptResponse(responseEntity: Response):
    jsn = responseEntity.json()
    decryptedKeyString = TranscryptService.RSADecryptString(jsn.get('privateKey'))
    decryptedIvString = TranscryptService.RSADecryptString(jsn.get('iv'))
    return json.loads(
        TranscryptService.AESDecrypt(
            base64.b64decode(decryptedKeyString.encode('utf-8')),
            base64.b64decode(decryptedIvString.encode('utf-8')),
            jsn.get('data'),
        )
    )
