import base64
import os
from Crypto.Cipher import AES, PKCS1_OAEP
from Crypto.Hash import SHA256
from Crypto.PublicKey import RSA
import applicationProperties as appProp


class TranscryptService:
    PRIVATE_KEY = RSA.import_key(appProp.PRIVATE_KEY)
    PUBLIC_KEY = RSA.import_key(appProp.PUBLIC_KEY)

    @staticmethod
    def RSAEncryptString(plaintext: str) -> str:
        cipher = PKCS1_OAEP.new(TranscryptService.PUBLIC_KEY, hashAlgo=SHA256)
        ciphertext = cipher.encrypt(plaintext.encode('utf-8'))
        return base64.b64encode(ciphertext).decode('utf-8')

    @staticmethod
    def RSADecryptString(b64_ciphertext: str) -> str:
        cipher = PKCS1_OAEP.new(TranscryptService.PRIVATE_KEY, hashAlgo=SHA256)
        ciphertext = base64.b64decode(b64_ciphertext.encode('utf-8'))
        plaintext = cipher.decrypt(ciphertext)
        return plaintext.decode('utf-8')

    @staticmethod
    def RSAEncryptBytes(plainbytes: bytes) -> str:
        cipher = PKCS1_OAEP.new(TranscryptService.PUBLIC_KEY, hashAlgo=SHA256)
        cipherbytes = cipher.encrypt(base64.b64encode(plainbytes))
        return base64.b64encode(cipherbytes).decode('utf-8')

    @staticmethod
    def RSADecryptBytes(cipherbytes: bytes) -> bytes:
        cipher = PKCS1_OAEP.new(TranscryptService.PRIVATE_KEY, hashAlgo=SHA256)
        return cipher.decrypt(cipherbytes)

    @staticmethod
    def generateAES():
        return os.urandom(32), os.urandom(12)

    @staticmethod
    def AESEncrypt(privKey: bytes, iv: bytes, plaintext: str) -> str:
        cipher = AES.new(privKey, AES.MODE_GCM, nonce=iv)
        ciphertext, tag = cipher.encrypt_and_digest(plaintext.encode('utf-8'))
        return base64.b64encode(ciphertext + tag).decode('utf-8')

    @staticmethod
    def AESDecrypt(privKey: bytes, iv: bytes, ciphertext: str) -> str:
        raw = base64.b64decode(ciphertext.encode('utf-8'))
        cipher = AES.new(privKey, AES.MODE_GCM, nonce=iv)
        plaintext = cipher.decrypt_and_verify(raw[:-16], raw[-16:])
        return plaintext.decode('utf-8')
