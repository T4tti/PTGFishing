from pymem import Pymem
import pymem.memory
import pymem.ressources.kernel32
import pymem.ressources.structure


class FishingService:
    offsetFishState = 324
    offsetRod = 549

    def __init__(self, baloAddress, pm):
        self.baloAddress = baloAddress
        self.pm = pm

    def getFishState(self):
        return self.pm.read_int(self.baloAddress + self.offsetFishState)

    def getBaloState(self):
        return self.pm.read_int(self.baloAddress)

    def isNotHoldingRod(self):
        return self.pm.read_int(self.baloAddress + self.offsetRod) == 0
